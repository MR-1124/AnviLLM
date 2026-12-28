//! What the window says while the model loads. A number that stands still looks broken. So where the
//! model can't say how far it is, words and the time take its place, until the number moves again.

use std::time::{Duration, Instant};

/// From here on only the getting ready is left.
const FILE_LOADED: f32 = 0.9;
/// So long may the number stand still.
const STILL: Duration = Duration::from_secs(1);
/// After this without any change the window says what can be wrong.
const TOO_STILL: Duration = Duration::from_secs(120);
/// Building the code for a graphics card took 4 to 6 minutes on two computers.
const LONG_BUILD: Duration = Duration::from_secs(10 * 60);

/// How far the model is, and since when.
#[derive(Default)]
pub struct Progress(Option<Now>);

#[derive(Clone, Copy)]
struct Now {
    part: f32,
    /// The code for the graphics card is built, only at the first start.
    building: bool,
    since: Instant,
}

impl Progress {
    /// Keep the newest number.
    pub fn note(&mut self, part: Option<f32>, building: bool) {
        if self.0.map(|now| (now.part, now.building)) != part.map(|part| (part, building)) {
            self.0 = part.map(|part| Now { part, building, since: Instant::now() });
        }
    }

    /// The text for the model's button. Without its name, because a long line is cut at its end.
    pub fn about(&self) -> String {
        match self.0 {
            None => "Loading".to_owned(),
            Some(now) if now.building => format!("First start · {}", now.time()),
            Some(now) if now.gets_ready() => format!("Getting ready · {} s", now.since.elapsed().as_secs()),
            Some(now) => format!("Loading {:.0}%", now.part * 100.0),
        }
    }

    /// The text for a message that was sent early.
    pub fn about_message(&self) -> String {
        let waits = "Your message is waiting for the model";
        match self.0 {
            None => waits.to_owned(),
            Some(now) if now.gets_ready() => {
                format!("Your message is waiting while the model gets ready · {} s", now.since.elapsed().as_secs())
            }
            Some(now) => format!("{waits} · {:.0}%", now.part * 100.0),
        }
    }

    /// What takes so long, when it needs an explanation. It is shown with and without a message.
    pub fn explained(&self) -> Option<String> {
        let now = self.0?;
        let still = now.since.elapsed();
        let text = match now.building {
            true if still < LONG_BUILD => {
                "First start: preparing for your GPU takes about 5 minutes and only happens once. Keep AnviLLM open"
            }
            true => "Preparing for your GPU is taking longer than the usual 5 minutes. Keep AnviLLM open",
            false if still < TOO_STILL => return None,
            false => "Loading has not made progress for a while. A slow or busy drive can cause that. If it stays stuck, restart AnviLLM",
        };
        Some(format!("{text} · {}", now.time()))
    }
}

impl Now {
    fn gets_ready(&self) -> bool {
        self.part >= FILE_LOADED && self.since.elapsed() >= STILL
    }

    fn time(&self) -> String {
        let seconds = self.since.elapsed().as_secs();
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(part: f32, building: bool, seconds: u64) -> Progress {
        Progress(Some(Now { part, building, since: Instant::now() - Duration::from_secs(seconds) }))
    }

    #[test]
    fn words_take_the_place_of_a_number_that_stands_still() {
        let mut progress = at(0.9, false, 7);
        progress.note(Some(0.9), false);
        assert_eq!(progress.about(), "Getting ready · 7 s");
        assert_eq!(progress.about_message(), "Your message is waiting while the model gets ready · 7 s");
        progress.note(Some(0.93), false);
        assert_eq!(progress.about(), "Loading 93%", "the number moves again");
        assert_eq!(at(0.4, false, 7).about(), "Loading 40%");
        assert_eq!(at(0.4, false, 7).explained(), None);
        assert_eq!(Progress::default().about(), "Loading");
        assert_eq!(Progress::default().explained(), None);
    }

    #[test]
    fn the_first_start_says_what_it_does_and_for_how_long() {
        let mut progress = at(0.0, false, 3);
        progress.note(Some(0.0), true);
        assert_eq!(progress.about(), "First start · 0:00", "the time of the building, not of the loading");
        let progress = at(0.0, true, 80);
        assert_eq!(progress.about(), "First start · 1:20");
        assert!(progress.explained().unwrap().contains("about 5 minutes and only happens once"));
        let long = at(0.0, true, 11 * 60).explained().unwrap();
        assert!(long.contains("longer than the usual") && long.ends_with("11:00"), "{long}");
    }

    #[test]
    fn a_number_that_stands_still_for_long_is_explained() {
        let still = at(0.4, false, 125).explained().unwrap();
        assert!(still.starts_with("Loading has not made progress") && still.ends_with("2:05"), "{still}");
    }
}
