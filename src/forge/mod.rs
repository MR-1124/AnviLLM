//! A cosy forge on the empty start screen, with a greeting that fits the time of the day.
//!
//! It must cost next to nothing. The picture is only in memory while it can be seen, and the fire
//! only moves while the window is in front.
//!
//! To take it out, revert the commit that brought it. It is this folder, `ui/forge.slint`, the
//! section "Appearance" of the settings, and one or two lines wherever `forge` is found.

use std::time::Duration;

use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};

use crate::app::{App, Shared};
use crate::{clock, AppWindow, ForgeView, SettingsPage};

/// Pictures of the fire, side by side in two rows. After the last comes the first.
const FRAMES: i32 = 8;
/// How long each is shown. Higher is calmer.
const PAUSE: Duration = Duration::from_millis(650);

pub struct Forge {
    /// The user wants to see it.
    pub on: bool,
    in_front: bool,
    timer: Timer,
}

impl Default for Forge {
    fn default() -> Self {
        Self { on: true, in_front: false, timer: Timer::default() }
    }
}

struct Time {
    /// The hour it begins.
    from: u32,
    greeting: &'static str,
    /// Drawn on the color of the window, which its soft edge fades into (`palette::WARM`).
    picture: &'static [u8],
}

/// Before the first one it is still night.
const TIMES: [Time; 4] = [
    Time { from: 6, greeting: "Good morning. The fire is lit.", picture: include_bytes!("art/morning.png") },
    Time { from: 10, greeting: "The forge is open.", picture: include_bytes!("art/day.png") },
    Time { from: 17, greeting: "One more sword tonight?", picture: include_bytes!("art/evening.png") },
    Time { from: 22, greeting: "The forge is warm.", picture: include_bytes!("art/night.png") },
];

fn time_at(hour: u32) -> usize {
    TIMES.iter().rposition(|time| time.from <= hour).unwrap_or(TIMES.len() - 1)
}

/// Light it on an empty chat, and put it out on any other.
pub fn update(ui: &AppWindow, app: &App) {
    let view = ui.global::<ForgeView>();
    let wanted = app.forge.on && ui.get_empty();
    if wanted && !view.get_shown() {
        load(&view, time_at(clock::hour()));
        view.set_shown(true);
    } else if !wanted && view.get_shown() {
        view.set_shown(false);
        view.set_sheet(Image::default());
    }
    let covered = ui.global::<SettingsPage>().get_shown();
    if !(wanted && app.forge.in_front) || covered {
        app.forge.timer.stop();
    } else if !app.forge.timer.running() {
        let weak = ui.as_weak();
        app.forge.timer.start(TimerMode::Repeated, PAUSE, move || step(&weak.unwrap()));
    }
}

/// The user looks at the window, or at another one.
pub fn in_front(ui: &AppWindow, app: &Shared, in_front: bool) {
    app.borrow_mut().forge.in_front = in_front;
    update(ui, &app.borrow());
}

pub fn switch(ui: &AppWindow, app: &Shared) {
    {
        let app = &mut *app.borrow_mut();
        app.forge.on = !app.forge.on;
        app.save_list();
    }
    update(ui, &app.borrow());
}

fn step(ui: &AppWindow) {
    let view = ui.global::<ForgeView>();
    let next = (view.get_frame() + 1) % FRAMES;
    let time = time_at(clock::hour());
    if next == 0 && time as i32 != view.get_time() {
        load(&view, time);
    }
    view.set_frame(next);
}

fn load(view: &ForgeView, time: usize) {
    let picture = image::load_from_memory(TIMES[time].picture).expect("the picture is part of the program").into_rgba8();
    let (width, height) = picture.dimensions();
    let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&picture, width, height);
    view.set_sheet(Image::from_rgba8(pixels));
    view.set_greeting(TIMES[time].greeting.into());
    view.set_time(time as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hour_has_its_picture() {
        let times: Vec<usize> = [0, 5, 6, 9, 10, 16, 17, 21, 22, 23].map(time_at).into();
        assert_eq!(times, [3, 3, 0, 0, 1, 1, 2, 2, 3, 3]);
        for time in TIMES {
            let picture = image::load_from_memory(time.picture).unwrap();
            assert_eq!((picture.width(), picture.height()), (4 * 144, 2 * 66));
        }
    }
}
