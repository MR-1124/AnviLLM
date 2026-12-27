//! The nine squares that move while the user waits for the model, and the words beside them.

use std::time::Instant;

use slint::ComponentHandle;

use crate::app::App;
use crate::context::grouped;
use crate::engine::State;
use crate::{AppWindow, Pulse};

/// A service that has sent nothing for this many seconds may be stuck.
const SILENT: u64 = 15;
/// Shorter thoughts need no count.
const LONG_THOUGHTS: u64 = 5;

/// Where the squares are in the chat.
#[derive(Clone, Copy, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    /// What comes before them on the same line.
    pub after: Before,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Before {
    Nothing,
    /// The line that says "Thinking".
    Thinking,
    /// The text that is being written needs no words.
    Text,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Doing {
    /// The code for the graphics card, only at the first start.
    Building,
    Loading,
    Looking,
    Reading,
    Thinking,
    Writing,
}

/// What the model does now, and since when.
#[derive(Default)]
pub struct Wait(Option<(Doing, Instant)>);

impl Wait {
    fn seconds(&mut self, doing: Doing) -> u64 {
        if self.0.is_none_or(|(before, _)| before != doing) {
            self.0 = Some((doing, Instant::now()));
        }
        self.0.map_or(0, |(_, since)| since.elapsed().as_secs())
    }
}

impl App {
    fn doing(&self) -> Doing {
        if self.model.building() {
            return Doing::Building;
        }
        if matches!(self.model.state(), State::Loading(_)) {
            return Doing::Loading;
        }
        if self.model.looking() {
            return Doing::Looking;
        }
        match self.chats[self.current].messages.last() {
            Some(message) if message.from_user || message.check.is_some() || !message.tools.is_empty() => Doing::Reading,
            Some(message) if message.source.is_empty() => Doing::Thinking,
            _ => Doing::Writing,
        }
    }

    /// Said when a cloud model has sent nothing for a while. The model on this computer is never lost.
    pub fn silence(&self) -> Option<String> {
        let host = self.model.cloud()?;
        let seconds = self.model.silence().as_secs();
        (seconds >= SILENT).then(|| match self.doing() {
            Doing::Reading => format!("no answer from {host} yet"),
            _ => format!("nothing new from {host} for {seconds} s"),
        })
    }

    /// How much the model has thought since its last answer or tool, so one sees that it goes on.
    fn thoughts(&self) -> Option<String> {
        let words = self.chats[self.current].messages.last()?.thinking.split_whitespace().count();
        (words > 0).then(|| format!("{} words", grouped(words)))
    }

    /// The part that is read, once there is progress to speak of.
    pub fn read_percent(&self) -> Option<u32> {
        let percent = (self.model.reading()? * 100.0) as u32;
        (percent > 0).then_some(percent)
    }
}

/// Put them in their place, or away when nothing is being written.
pub fn show(ui: &AppWindow, app: &mut App, spot: Option<Spot>) {
    let pulse = ui.global::<Pulse>();
    pulse.set_shown(spot.is_some());
    if let Some(spot) = spot {
        pulse.set_left(spot.x);
        pulse.set_top(spot.y);
    } else if !app.busy {
        app.wait = Wait::default();
    }
    app.pulse = spot;
    tell(ui, app);
}

/// Bring the words up to date. Nobody sees a minimized window, so they stand still there.
pub fn tell(ui: &AppWindow, app: &mut App) {
    let Some(spot) = app.pulse else {
        return;
    };
    let doing = app.doing();
    let seconds = app.wait.seconds(doing);
    let pulse = ui.global::<Pulse>();
    pulse.set_moves(!ui.window().is_minimized());
    let mut text = words(doing, app.read_percent(), seconds, spot.after);
    if !text.is_empty() {
        let thoughts = || app.thoughts().filter(|_| doing == Doing::Thinking && seconds >= LONG_THOUGHTS);
        for more in [thoughts(), app.silence()].into_iter().flatten() {
            text += &format!(" · {more}");
        }
    }
    pulse.set_words(text.into());
}

fn words(doing: Doing, percent: Option<u32>, seconds: u64, after: Before) -> String {
    let name = match (after, doing) {
        (Before::Text, _) | (_, Doing::Writing) => return String::new(),
        (Before::Thinking, _) => "",
        (_, Doing::Building) => "Preparing for your graphics card, only this first time",
        (_, Doing::Loading) => "Waiting for the model to load",
        (_, Doing::Looking) => "Looking at the picture",
        (_, Doing::Reading) if percent.is_some() => "Reading",
        // Picked by the user for the time before the first word.
        (_, Doing::Reading) => "Forging",
        (_, Doing::Thinking) => "Thinking",
    };
    let mut parts = Vec::new();
    if !name.is_empty() {
        parts.push(name.to_owned());
    }
    if let (Doing::Reading, Some(percent)) = (doing, percent) {
        parts.push(format!("{percent} %"));
    }
    if seconds > 0 {
        parts.push(format!("{seconds} s"));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_the_user_waits_for() {
        assert_eq!(words(Doing::Reading, None, 0, Before::Nothing), "Forging");
        assert_eq!(words(Doing::Reading, Some(40), 6, Before::Nothing), "Reading · 40 % · 6 s");
        assert_eq!(words(Doing::Thinking, None, 12, Before::Thinking), "12 s");
        assert_eq!(words(Doing::Writing, None, 12, Before::Text), "");
    }

    #[test]
    fn every_kind_of_work_has_its_own_time() {
        let mut wait = Wait(Some((Doing::Reading, Instant::now() - std::time::Duration::from_secs(9))));
        assert_eq!(wait.seconds(Doing::Reading), 9);
        assert_eq!(wait.seconds(Doing::Thinking), 0);
    }
}
