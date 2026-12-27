//! Tells the user that an answer is ready, or that a tool waits for permission, while they do
//! something else. The window's button in the taskbar lights up, and a notification comes with it.

use std::time::{Duration, Instant};

use slint::winit_030::winit::window::{UserAttentionType, Window};
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;

use crate::app::Shared;
use crate::{status, AppWindow};

#[cfg(windows)]
mod balloon;

/// Nobody walks away from an answer that comes sooner than this.
const LONG: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Done,
    /// Its result has just opened by itself, and that says it already.
    Opened,
    Failed,
    /// It has used tools for long and waits for a "Continue".
    Paused,
    /// A tool waits for Allow or Deny. That stops everything, so it is told at once.
    Asking,
}

impl Reason {
    fn words(self) -> &'static str {
        match self {
            Reason::Done | Reason::Opened => "The answer is ready",
            Reason::Paused => "The model paused and wants to go on",
            Reason::Failed => "The model could not answer",
            Reason::Asking => "A tool waits for your permission",
        }
    }

    /// More than the light in the taskbar.
    fn shows(self) -> bool {
        self != Reason::Opened
    }

    fn matters(self, after: Duration) -> bool {
        self == Reason::Asking || after >= LONG
    }
}

pub struct Notify {
    /// Notifications are wanted. The taskbar lights up either way.
    pub on: bool,
    asked: Instant,
}

impl Default for Notify {
    fn default() -> Self {
        Self { on: true, asked: Instant::now() }
    }
}

impl Notify {
    pub fn new_question(&mut self) {
        self.asked = Instant::now();
    }

    fn wants(&self, reason: Reason) -> bool {
        reason.matters(self.asked.elapsed())
    }
}

pub fn is_minimized(ui: &AppWindow) -> bool {
    ui.window().with_winit_window(Window::is_minimized).flatten().unwrap_or(false)
}

/// On Linux a minimized window can still count as focused.
fn in_front(ui: &AppWindow) -> bool {
    ui.window().with_winit_window(Window::has_focus).unwrap_or(true) && !is_minimized(ui)
}

/// AnviLLM opens a file, and its program comes in front. A user who was here is still looking, so
/// the wait begins anew: only if the answer goes on for long is its end worth a notification.
pub fn opens_file(ui: &AppWindow, app: &Shared) {
    if in_front(ui) {
        app.borrow_mut().notify.new_question();
    }
}

/// Does nothing while the user has the window in front.
pub fn tell(ui: &AppWindow, app: &Shared, reason: Reason) {
    let app = app.borrow();
    if in_front(ui) || !app.notify.wants(reason) {
        return;
    }
    ui.window().with_winit_window(|window| {
        window.request_user_attention(Some(UserAttentionType::Informational));
    });
    if app.notify.on && reason.shows() {
        show(ui, reason.words(), &app.chats[app.current].title);
    }
}

#[cfg(windows)]
fn show(ui: &AppWindow, title: &str, text: &str) {
    let weak = ui.as_weak();
    balloon::show(title, text, move || {
        // The click can arrive in the middle of a Slint call, so answer from the event loop.
        let _ = weak.upgrade_in_event_loop(|ui| {
            ui.window().with_winit_window(|window| {
                window.set_minimized(false);
                window.focus_window();
            });
        });
    });
}

/// Only Windows is asked to show one. The rest is for building and testing.
#[cfg(not(windows))]
fn show(_ui: &AppWindow, title: &str, text: &str) {
    eprintln!("notification: {title} / {text}");
}

/// The user looks at the window again, or closes it.
pub fn seen() {
    #[cfg(windows)]
    balloon::remove();
}

pub fn switch(ui: &AppWindow, app: &Shared) {
    {
        let app = &mut *app.borrow_mut();
        app.notify.on = !app.notify.on;
        app.notice = Some(match app.notify.on {
            true => "Notifications are on, for when you do something else meanwhile".to_owned(),
            false => "Notifications are off. The taskbar still shows when an answer is ready".to_owned(),
        });
        app.save_list();
    }
    status::refresh(ui, app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_waits_and_questions_are_told() {
        let soon = Duration::from_secs(3);
        assert!(!Reason::Done.matters(soon));
        assert!(!Reason::Failed.matters(soon));
        assert!(Reason::Asking.matters(soon));
        assert!(Reason::Done.matters(LONG));
        assert!(Reason::Opened.matters(LONG) && !Reason::Opened.shows() && Reason::Done.shows());
    }

    #[test]
    fn a_file_that_opens_in_front_of_the_user_is_enough() {
        let Some(long_ago) = Instant::now().checked_sub(LONG * 2) else { return };
        let mut notify = Notify { asked: long_ago, ..Notify::default() };
        assert!(notify.wants(Reason::Done));
        notify.new_question();
        assert!(!notify.wants(Reason::Done) && notify.wants(Reason::Asking));
    }
}
