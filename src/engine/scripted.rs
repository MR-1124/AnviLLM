//! Prepared replies, written at a steady speed. They stand in for a model and use the
//! connection exactly as a real one does.

use std::time::{Duration, Instant};

use super::{Info, Job, Link, Model, Role, Usage};
use crate::demo;
use crate::effort::{Effort, Offered};
use crate::experts::{RecordedExperts, RECORDING};
use crate::script::{self, Reply};
use crate::tools::{DENIED, NO_FOLDER};

/// The recorded model checked two tokens per step: the next one and a guess after it.
const TOKENS_PER_STEP: usize = 2;
const CONTEXT_TOKENS: usize = 32_768;

pub struct Scripted {
    pub loading: Duration,
    pub reading: Duration,
    /// Time for one token.
    pub token: Duration,
}

impl Default for Scripted {
    /// Close to AnviLLM's own benchmarks: 31 tokens per second.
    fn default() -> Self {
        Self {
            loading: Duration::from_secs(4),
            reading: Duration::from_millis(900),
            token: Duration::from_micros(32_258),
        }
    }
}

impl Model for Scripted {
    fn name(&self) -> String {
        "Qwen4 35B-A3B · simulated".to_owned()
    }

    fn simulated(&self) -> bool {
        true
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        let experts = link.experts();
        let mut recording = RecordedExperts::new(RECORDING).ok_or("The recording is damaged")?;
        experts.describe(recording.source());
        let loading = link.loading();
        for part in 0..20 {
            if !loading(part as f32 / 20.0) {
                return Ok(());
            }
            std::thread::sleep(self.loading / 20);
        }
        let mut replies = 0;
        let mut last: Option<&'static Reply> = None;
        let info = Info { context_tokens: CONTEXT_TOKENS, pictures: true, efforts: Offered::ALL };
        link.serve(info, |job| {
            let reply = match tools_worked(job) {
                Some(worked) => {
                    let next = last.and_then(|reply| reply.next).ok_or("Nothing is prepared")?;
                    if worked { next.worked } else { next.denied }
                }
                None => {
                    replies += 1;
                    reply_to(job, replies - 1)
                }
            };
            last = Some(reply);
            self.read(job);
            Ok(self.write(job, reply, || {
                if experts.requested() {
                    experts.report(recording.next_step());
                }
            }))
        });
        Ok(())
    }
}

impl Scripted {
    fn read(&self, job: &Job) {
        for part in 0..10 {
            job.reading(part, 10);
            if !job.stopped() {
                std::thread::sleep(self.reading / 10);
            }
        }
    }

    /// `step` is called for every step of the model.
    fn write(&self, job: &Job, reply: &Reply, mut step: impl FnMut()) -> Usage {
        let thinking = thoughts(reply.thinking, job.request.effort);
        let text = match thinking {
            "" => reply.text.to_owned(),
            _ => format!("{thinking}\n</think>\n\n{}", reply.text),
        };
        job.starts_thinking(!thinking.is_empty());
        let started = Instant::now();
        let mut from = 0;
        let mut written = 0;
        for end in token_ends(&text) {
            if job.stopped() {
                break;
            }
            if written % TOKENS_PER_STEP == 0 {
                step();
            }
            written += 1;
            // From the beginning, so that short sleeps that take too long don't add up.
            let due = self.token * written as u32;
            std::thread::sleep(due.saturating_sub(started.elapsed()));
            job.write(&text[from..end]);
            from = end;
        }
        let letters: usize = job.request.turns.iter().map(|turn| turn.text.len() + turn.thinking.len()).sum();
        Usage { written, writing: started.elapsed(), context: letters / 4 + written, read: None, cut: false, unseen: 0 }
    }
}

/// `None` when the last turn is a question.
fn tools_worked(job: &Job) -> Option<bool> {
    let results = job.request.turns.iter().rev().take_while(|turn| turn.role == Role::Tool);
    let results: Vec<_> = results.map(|turn| turn.text.as_str()).collect();
    let refused = |text: &&str| *text == DENIED || *text == NO_FOLDER;
    (!results.is_empty()).then(|| !results.iter().any(refused))
}

fn reply_to(job: &Job, turn: usize) -> &'static Reply {
    match job.request.turns.last() {
        Some(question) if !question.pictures.is_empty() => &demo::PICTURE,
        question => script::reply_to(question.map_or("", |turn| &turn.text), turn),
    }
}

/// Less effort means fewer thoughts, as with the real model.
fn thoughts(all: &'static str, effort: Effort) -> &'static str {
    match effort {
        Effort::XHigh | Effort::Usual | Effort::High => all,
        Effort::Low => all.split_inclusive('.').next().unwrap_or_default(),
        Effort::Off => "",
    }
}

/// Cut text into pieces about as long as model tokens.
fn token_ends(text: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut length = 0;
    for (at, ch) in text.char_indices() {
        if length > 0 && (length >= 5 || ch == ' ' || ch == '\n') {
            ends.push(at);
            length = 0;
        }
        length += 1;
    }
    if !text.is_empty() {
        ends.push(text.len());
    }
    ends
}
