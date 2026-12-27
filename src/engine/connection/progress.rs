//! What the window can say about an answer while it is on its way.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::Connection;

impl Connection {
    /// The part of the prompt that is read, from 0 to 1, while the model reads.
    pub fn reading(&self) -> Option<f32> {
        let ahead = || self.ahead.as_ref()?.reading;
        let (done, total) = self.current.as_ref()?.reading.or_else(ahead)?;
        (total > 0).then(|| (done as f32 / total as f32).min(1.0))
    }

    /// Not every service can turn the thoughts of its models off.
    pub fn disobeyed(&self) -> bool {
        self.disobeyed
    }

    /// Lines of the call that is on its way and can't be read yet.
    pub fn coming(&self) -> usize {
        self.current.as_ref().map_or(0, |current| current.coming)
    }

    /// How long nothing has come from the model.
    pub fn silence(&self) -> Duration {
        self.current.as_ref().map_or(Duration::ZERO, |current| current.heard.elapsed())
    }

    /// It is looking at a picture, which has no progress and can't be interrupted.
    pub fn looking(&self) -> bool {
        self.current.is_some() && self.shared.looking.load(Ordering::Relaxed)
    }

    /// Tokens for the current or last question, and their speed.
    pub fn speed(&self) -> String {
        let (tokens, exact, time) = self.count.so_far(self.cloud.is_some());
        let speed = tokens as f32 / time.as_secs_f32().max(0.001);
        match (tokens, self.simulated) {
            (0, _) => "nothing written".to_owned(),
            (_, true) => format!("{tokens} tokens at a simulated {speed:.0} tok/s"),
            (_, false) if self.cloud.is_none() => format!("{tokens} tokens · decode {speed:.1} tok/s"),
            (_, false) if exact => format!("{tokens} tokens at {speed:.1} tok/s"),
            (_, false) => format!("about {tokens} tokens at {speed:.0} tok/s"),
        }
    }
}
