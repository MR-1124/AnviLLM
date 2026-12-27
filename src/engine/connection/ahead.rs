//! Reading ahead: after an answer that made room, the model reads the shorter chat at once instead
//! of when the next question comes. The question then has to wait for the rest of it at most.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use super::Connection;
use crate::effort::Effort;
use crate::engine::link::Event;
use crate::engine::{tools_json, Job, Request, Turn};
use crate::transcript::Message;

/// The chat that the model is reading while nobody has asked anything.
pub(super) struct Ahead {
    turns: Vec<Turn>,
    effort: Effort,
    tools: String,
    news: Receiver<Event>,
    stop: Arc<AtomicBool>,
    pub reading: Option<(usize, usize)>,
}

impl Ahead {
    /// The question goes on from exactly what is being read.
    fn helps(&self, request: &Request) -> bool {
        self.effort == request.effort && request.turns.starts_with(&self.turns) && self.tools == tools_json()
    }
}

impl Connection {
    /// The chat has ended with an answer, and the next question will probably go on from there. Only
    /// for the model on this computer: nothing is sent anywhere without a question.
    pub fn read_ahead(&mut self, chat: &[Message], pictures: &Path, effort: Effort) {
        self.stop_ahead();
        let Some(jobs) = self.jobs.as_ref().filter(|_| self.cloud.is_none() && self.current.is_none()) else {
            return;
        };
        let request = Request { conversation: self.conversation.clone(), ..Request::new(chat, pictures, effort) };
        let (turns, tools) = (request.turns.clone(), tools_json());
        let (out, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let job = Job { request, ahead: true, out, stop: stop.clone(), splitter: Default::default() };
        if jobs.send(job).is_ok() {
            self.ahead = Some(Ahead { turns, effort, tools, news, stop, reading: None });
        }
    }

    /// The user has gone to another chat, or asks something else.
    pub fn stop_ahead(&mut self) {
        if let Some(ahead) = self.ahead.take() {
            ahead.stop.store(true, Ordering::Relaxed);
        }
    }

    /// A question is about to be sent. What helps it is read to the end first.
    pub(super) fn keep_ahead_for(&mut self, request: &Request) {
        self.hear_ahead();
        if self.ahead.as_ref().is_some_and(|ahead| !ahead.helps(request)) {
            self.stop_ahead();
        }
    }

    pub(super) fn hear_ahead(&mut self) {
        while let Some(ahead) = &mut self.ahead {
            match ahead.news.try_recv() {
                Ok(Event::Reading { done, total }) => ahead.reading = Some((done, total)),
                // A problem comes up again with the question, which can tell the user.
                Ok(Event::Done(_) | Event::Failed(_)) | Err(TryRecvError::Disconnected) => self.ahead = None,
                Ok(_) => {}
                Err(TryRecvError::Empty) => return,
            }
            if let Some(current) = &mut self.current {
                current.heard = Instant::now();
            }
        }
    }

    #[cfg(test)]
    pub fn reads_ahead(&mut self) -> bool {
        self.hear_ahead();
        self.ahead.is_some()
    }
}
