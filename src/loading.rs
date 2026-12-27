//! What the window says while the model loads. After its file, the model still gets ready, and it
//! can't always say how far it is with that. A number that stands still looks broken, so words
//! and the time take its place, until the number moves again.

use std::time::{Duration, Instant};

/// From here on only the getting ready is left.
const FILE_LOADED: f32 = 0.9;
/// So long may the number stand still.
const STILL: Duration = Duration::from_secs(1);

/// How far the model is, and since when.
#[derive(Default)]
pub struct Progress(Option<(f32, Instant)>);

impl Progress {
    /// Keep the newest number.
    pub fn note(&mut self, part: Option<f32>) {
        if self.0.map(|(before, _)| before) != part {
            self.0 = part.map(|part| (part, Instant::now()));
        }
    }

    /// The text for the model's button. Without its name, because a long line is cut at its end.
    pub fn about(&self) -> String {
        match self.0.map(|(part, since)| (part, since.elapsed())) {
            None => "Loading".to_owned(),
            Some((part, still)) if gets_ready(part, still) => format!("Getting ready · {} s", still.as_secs()),
            Some((part, _)) => format!("Loading {:.0} %", part * 100.0),
        }
    }

    /// The text for a message that was sent early.
    pub fn about_message(&self) -> String {
        let waits = "Your message waits for the model";
        match self.0.map(|(part, since)| (part, since.elapsed())) {
            None => waits.to_owned(),
            Some((part, still)) if gets_ready(part, still) => {
                format!("Your message waits, the model gets ready · {} s", still.as_secs())
            }
            Some((part, _)) => format!("{waits} · {:.0} %", part * 100.0),
        }
    }
}

fn gets_ready(part: f32, still: Duration) -> bool {
    part >= FILE_LOADED && still >= STILL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_take_the_place_of_a_number_that_stands_still() {
        let since = |seconds| Instant::now() - Duration::from_secs(seconds);
        let mut progress = Progress(Some((0.9, since(7))));
        progress.note(Some(0.9));
        assert_eq!(progress.about(), "Getting ready · 7 s");
        assert_eq!(progress.about_message(), "Your message waits, the model gets ready · 7 s");
        progress.note(Some(0.93));
        assert_eq!(progress.about(), "Loading 93 %", "the number moves again");
        assert_eq!(Progress(Some((0.4, since(7)))).about(), "Loading 40 %");
        assert_eq!(Progress::default().about(), "Loading");
    }
}
