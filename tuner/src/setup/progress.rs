//! What the window shows while a model is loaded.

use std::time::{Duration, Instant};

use slint::{ComponentHandle, Weak};

use super::fetch::Doing;
use super::models::{List, Model};
use super::pace::{time_left, Pace};
use crate::{Setup, TuneWindow};

const EVERY: Duration = Duration::from_millis(250);

pub struct Progress {
    window: Weak<TuneWindow>,
    all: u64,
    /// See `List::shown`.
    shown: f64,
    pace: Pace,
    last: Option<(Instant, Doing)>,
}

impl Progress {
    pub fn new(window: Weak<TuneWindow>, list: &List, model: &Model) -> Self {
        Self { window, all: model.bytes(), shown: list.shown, pace: Pace::default(), last: None }
    }

    pub fn tell(&mut self, doing: Doing, done: u64) {
        let now = Instant::now();
        let before = self.last.map(|(_, doing)| doing);
        if before == Some(doing) && self.last.is_some_and(|(then, _)| now - then < EVERY) {
            return;
        }
        self.last = Some((now, doing));
        if before != Some(doing) {
            self.pace.forget();
        }
        let speed = self.pace.add(now, done);
        let step = match doing {
            Doing::Loading => "Downloading",
            Doing::Waiting => "The connection is gone. Trying again, and nothing is lost",
            Doing::Checking => "Checking that the file arrived whole",
        };
        let amount = self.amount(doing, done, speed);
        let part = done as f32 / self.all as f32;
        let _ = self.window.upgrade_in_event_loop(move |ui| {
            let view = ui.global::<Setup>();
            view.set_step(step.into());
            view.set_amount(amount.into());
            view.set_part(part);
        });
    }

    fn amount(&self, doing: Doing, done: u64, speed: Option<f64>) -> String {
        let gb = |bytes: u64| bytes as f64 * self.shown / 1e9;
        let amount = format!("{:.1} of {:.1} GB", gb(done), gb(self.all));
        match speed.filter(|_| doing == Doing::Loading) {
            Some(speed) => {
                let left = time_left((self.all - done.min(self.all)) as f64 / speed);
                format!("{amount}, {:.0} MB/s, {left}", speed * self.shown / 1e6)
            }
            None => amount,
        }
    }
}
