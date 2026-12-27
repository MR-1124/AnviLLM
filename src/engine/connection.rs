//! The window's end of the connection. Nothing here waits, except closing.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use self::ahead::Ahead;
use super::count::Count;
use super::link::{Event, Shared};
use super::{Info, Job, Link, Model, Request, Usage};
use crate::effort::{Effort, Offered};
use crate::experts::ExpertBoard;
use crate::transcript::Message;

mod ahead;
mod progress;
mod unloaded;

/// A model that is still busy after this is left behind when the window closes.
const CLOSING: Duration = Duration::from_secs(3);

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    /// The part that is loaded, from 0 to 1, if the model can tell. Messages wait meanwhile.
    Loading(Option<f32>),
    Ready(Info),
    Failed(String),
    /// The user wants the memory back, and the model is letting it go.
    Unloading,
    /// No model is in the memory until one is loaded again.
    Unloaded,
}

pub enum News {
    /// More of the thoughts that come before the answer.
    Thinking(String),
    Text(String),
    Done(Usage),
    Failed(String),
}

pub struct Connection {
    name: String,
    simulated: bool,
    cloud: Option<String>,
    origin: Option<String>,
    /// A random name for the chat it talks about.
    pub conversation: String,
    jobs: Option<Sender<Job>>,
    shared: Arc<Shared>,
    experts: Arc<ExpertBoard>,
    thread: Option<JoinHandle<()>>,
    current: Option<Current>,
    /// What it reads before anybody has asked.
    ahead: Option<Ahead>,
    count: Count,
    effort: Effort,
    /// It thought about the current question although thinking is off.
    disobeyed: bool,
}

/// The answer that is on its way.
struct Current {
    news: Receiver<Event>,
    stop: Arc<AtomicBool>,
    reading: Option<(usize, usize)>,
    /// Lines of a call that has not been passed on yet.
    coming: usize,
    /// When the last sign of life came.
    heard: Instant,
}

impl Connection {
    pub fn open(model: Box<dyn Model>) -> Self {
        Self::open_after(model, None)
    }

    /// Change to another model. The one before gives its memory back meanwhile, and a model that
    /// runs on this computer waits for that before it loads.
    pub fn replace(&mut self, model: Box<dyn Model>) {
        self.stop();
        self.shared.closing.store(true, Ordering::Relaxed);
        self.jobs = None;
        *self = Self::open_after(model, self.thread.take());
    }

    fn open_after(model: Box<dyn Model>, mut before: Option<JoinHandle<()>>) -> Self {
        let (name, simulated, cloud, origin) = (model.name(), model.simulated(), model.cloud(), model.origin());
        let here = cloud.is_none();
        let (jobs, waiting) = channel();
        let experts = Arc::new(ExpertBoard::default());
        let shared = Arc::new(Shared {
            state: Mutex::new(model.at_first()),
            closing: AtomicBool::new(false),
            looking: AtomicBool::new(false),
            building: AtomicBool::new(false),
        });
        let link = Link { shared: shared.clone(), jobs: waiting, experts: experts.clone(), reads_ahead: false };
        let ended = shared.clone();
        let thread = std::thread::Builder::new().name("model".to_owned()).spawn(move || {
            let mut leave = || before.take().map(JoinHandle::join);
            if here {
                leave();
            }
            let result = model.run(link);
            ended.set(State::Failed(match result {
                Ok(()) => "The model has stopped".to_owned(),
                Err(problem) => problem,
            }));
            // So whoever waits for this thread waits for all earlier models.
            leave();
        });
        if let Err(error) = &thread {
            shared.set(State::Failed(error.to_string()));
        }
        Self {
            name,
            simulated,
            cloud,
            origin,
            conversation: String::new(),
            jobs: Some(jobs),
            shared,
            experts,
            thread: thread.ok(),
            current: None,
            ahead: None,
            count: Count::default(),
            effort: Effort::default(),
            disobeyed: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn simulated(&self) -> bool {
        self.simulated
    }

    /// Where the chat is sent, when the model is not on this computer.
    pub fn cloud(&self) -> Option<&str> {
        self.cloud.as_deref()
    }

    /// Which service exactly, for what only that one may know.
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    pub fn state(&self) -> State {
        self.shared.state.lock().unwrap_or_else(|broken| broken.into_inner()).clone()
    }

    /// The code for this graphics card is built, which takes minutes but happens only once.
    pub fn building(&self) -> bool {
        matches!(self.state(), State::Loading(_)) && self.shared.building.load(Ordering::Relaxed)
    }

    /// `None` until the model is loaded.
    pub fn info(&self) -> Option<Info> {
        match self.state() {
            State::Ready(info) => Some(info),
            _ => None,
        }
    }

    /// The thinking levels of the model. While it loads nobody knows, so all of them.
    pub fn efforts(&self) -> Offered {
        self.info().map_or(Offered::ALL, |info| info.efforts)
    }

    pub fn experts(&self) -> Arc<ExpertBoard> {
        self.experts.clone()
    }

    /// Answer the last message of the chat. The window calls [`Self::poll`] until it is done.
    pub fn start(&mut self, chat: &[Message], pictures: &Path, effort: Effort) {
        self.count = Count::default();
        self.disobeyed = false;
        self.go_on(chat, pictures, effort);
    }

    /// Go on with the same question after the tool calls of the last message have ended.
    pub fn go_on(&mut self, chat: &[Message], pictures: &Path, effort: Effort) {
        self.stop_answer();
        self.effort = effort;
        let (out, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let request = Request { conversation: self.conversation.clone(), ..Request::new(chat, pictures, effort) };
        self.keep_ahead_for(&request);
        let job = Job { request, ahead: false, out, stop: stop.clone(), splitter: Default::default() };
        // If the model is gone, the job is dropped here and `poll` reports why.
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
        self.current = Some(Current { news, stop, reading: None, coming: 0, heard: Instant::now() });
    }

    /// What has arrived since the last call.
    pub fn poll(&mut self) -> Vec<News> {
        self.hear_ahead();
        let mut news: Vec<News> = Vec::new();
        while let Some(current) = &mut self.current {
            let event = current.news.try_recv();
            if event.is_ok() {
                current.heard = Instant::now();
            }
            match event {
                Ok(Event::Reading { done, total }) => current.reading = Some((done, total)),
                Ok(Event::Coming { lines, letters }) => {
                    current.coming = lines;
                    self.count.wait_for(letters);
                    // Nothing to read yet, but the line about the call has changed.
                    if !matches!(news.last(), Some(News::Text(_))) {
                        news.push(News::Text(String::new()));
                    }
                }
                Ok(Event::Written { thinking, text }) => {
                    current.reading = None;
                    self.disobeyed |= thinking && self.effort == Effort::Off;
                    self.count.piece(text.len());
                    match (news.last_mut(), thinking) {
                        (Some(News::Thinking(all)), true) | (Some(News::Text(all)), false) => {
                            all.push_str(&text);
                        }
                        (_, true) => news.push(News::Thinking(text)),
                        (_, false) => news.push(News::Text(text)),
                    }
                }
                Ok(Event::Done(usage)) => {
                    self.count.add(usage);
                    self.current = None;
                    news.push(News::Done(usage));
                }
                Ok(Event::Failed(problem)) => {
                    self.current = None;
                    news.push(News::Failed(problem));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.current = None;
                    news.push(News::Failed(match self.state() {
                        State::Failed(problem) => problem,
                        _ => "The model has stopped".to_owned(),
                    }));
                }
            }
        }
        news
    }

    /// The model may need a moment to notice. What it still writes is not heard any more.
    pub fn stop(&mut self) {
        self.stop_ahead();
        self.stop_answer();
    }

    fn stop_answer(&mut self) {
        if let Some(current) = self.current.take() {
            current.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Let the model finish cleanly before the program ends. `false` when it still works: a large
    /// piece of text or a picture can't be interrupted.
    pub fn close(&mut self) -> bool {
        self.stop();
        self.shared.closing.store(true, Ordering::Relaxed);
        self.jobs = None;
        let Some(thread) = self.thread.take() else {
            return true;
        };
        let started = Instant::now();
        while !thread.is_finished() && started.elapsed() < CLOSING {
            std::thread::sleep(Duration::from_millis(5));
        }
        thread.is_finished()
    }
}
