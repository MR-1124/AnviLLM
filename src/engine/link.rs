//! The model's end of the connection.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::split::Splitter;
use super::{Request, State};
use crate::effort::Offered;
use crate::experts::ExpertBoard;

/// What the window should know about a loaded model.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Info {
    pub context_tokens: usize,
    /// It can look at pictures. If not, it is told that there are some.
    pub pictures: bool,
    /// The thinking levels it has.
    pub efforts: Offered,
}

/// Counts for one finished answer.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Usage {
    /// Tokens written, thoughts included, and the time it took without reading the prompt.
    pub written: usize,
    pub writing: Duration,
    /// Tokens of the prompt that were really read, without those it still knew, and the time.
    /// `None` when the model doesn't say, or when it looked at a picture meanwhile.
    pub read: Option<(usize, Duration)>,
    /// How full the context is now.
    pub context: usize,
    /// It had more to say, but there was no room for more tokens.
    pub cut: bool,
    /// Pictures of the chat that it did not get to see.
    pub unseen: usize,
}

pub(super) enum Event {
    Reading { done: usize, total: usize },
    Written { thinking: bool, text: String },
    /// Lines and letters of a call that can only be passed on when it is whole.
    Coming { lines: usize, letters: usize },
    Done(Usage),
    Failed(String),
}

/// What both threads can see at any time.
pub(super) struct Shared {
    pub state: Mutex<State>,
    pub closing: AtomicBool,
    pub looking: AtomicBool,
    pub building: AtomicBool,
}

impl Shared {
    pub fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(|broken| broken.into_inner()) = state;
    }
}

pub struct Link {
    pub(super) shared: Arc<Shared>,
    pub(super) jobs: Receiver<Job>,
    pub(super) experts: Arc<ExpertBoard>,
    pub(super) reads_ahead: bool,
}

impl Link {
    /// Tells the window how far loading is, from 0 to 1. It answers `false` when the window has
    /// closed and loading should be given up.
    pub fn loading(&self) -> impl Fn(f32) -> bool + Send + 'static {
        let shared = self.shared.clone();
        move |done| {
            shared.set(State::Loading(Some(done.clamp(0.0, 1.0))));
            !shared.closing.load(Ordering::Relaxed)
        }
    }

    /// Where a model with experts reports which ones it used.
    pub fn experts(&self) -> Arc<ExpertBoard> {
        self.experts.clone()
    }

    /// Where the model says that it starts (`true`) or stops looking at a picture.
    #[cfg(any(test, feature = "strata"))]
    pub fn looking(&self) -> impl Fn(bool) + Send + 'static {
        let shared = self.shared.clone();
        move |looking| shared.looking.store(looking, Ordering::Relaxed)
    }

    /// Where the model says that the code for the graphics card is built (`true`), or that this has ended.
    #[cfg(any(test, feature = "strata"))]
    pub fn building(&self) -> impl Fn(bool) + Send + 'static {
        let shared = self.shared.clone();
        move |building| shared.building.store(building, Ordering::Relaxed)
    }

    /// The model wants jobs with [`Job::ahead`] too. Without this they are passed over.
    #[cfg(any(test, feature = "strata"))]
    pub fn reading_ahead(self) -> Self {
        Self { reads_ahead: true, ..self }
    }

    /// The model is loaded. Answer one message after the other, until the window closes.
    pub fn serve(self, info: Info, mut answer: impl FnMut(&Job) -> Result<Usage, String>) {
        self.shared.set(State::Ready(info));
        while let Ok(mut job) = self.jobs.recv() {
            if job.stopped() || job.ahead && !self.reads_ahead {
                continue;
            }
            let hidden = if info.pictures { 0 } else { job.request.describe_pictures() };
            job.request.effort = info.efforts.nearest(job.request.effort);
            let result = answer(&job);
            job.flush();
            job.send(match result {
                Ok(usage) => Event::Done(Usage { unseen: usage.unseen + hidden, ..usage }),
                Err(problem) => Event::Failed(problem),
            });
        }
    }
}

/// One answer to write. All methods take `&self`, so several callbacks can share it.
pub struct Job {
    pub request: Request,
    /// Nobody has asked yet: only read the chat, so the next question has less to wait for.
    pub ahead: bool,
    pub(super) out: Sender<Event>,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) splitter: RefCell<Splitter>,
}

impl Job {
    /// The user does not want this answer any more. Look at it at least once per token, and
    /// while reading the prompt.
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// How many tokens of the prompt have been read.
    pub fn reading(&self, done: usize, total: usize) {
        self.send(Event::Reading { done, total });
    }

    /// Whether the prompt ended with an open `<think>`. Call it before the first [`Self::write`].
    pub fn starts_thinking(&self, thinking: bool) {
        *self.splitter.borrow_mut() = Splitter::new(thinking);
    }

    /// The next piece of the answer, exactly as the model writes it: with its thoughts, tags and
    /// tool calls.
    pub fn write(&self, piece: &str) {
        for (thinking, text) in self.splitter.borrow_mut().push(piece) {
            self.send(Event::Written { thinking, text });
        }
    }

    /// The next piece of the thoughts, when they arrive apart from the answer.
    pub fn write_thoughts(&self, piece: &str) {
        if let Some(text) = self.splitter.borrow_mut().push_thoughts(piece) {
            self.send(Event::Written { thinking: true, text });
        }
    }

    /// More of a call has arrived, which can only be written out later. So much of it waits by now.
    pub fn coming(&self, lines: usize, letters: usize) {
        self.send(Event::Coming { lines, letters });
    }

    fn flush(&self) {
        if let Some((thinking, text)) = self.splitter.borrow_mut().finish() {
            self.send(Event::Written { thinking, text });
        }
    }

    /// Nobody listens any more after a stop, which is fine.
    fn send(&self, event: Event) {
        let _ = self.out.send(event);
    }
}
