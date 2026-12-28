//! Tells the user that an answer is ready, or that a tool waits for permission, while they do
//! something else. The window's button in the taskbar lights up, and a notification comes with it.

use std::time::{Duration, Instant};

use slint::winit_030::winit::window::UserAttentionType;
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;

use crate::app::Shared;
use crate::{status, AppWindow};

#[cfg(windows)]
mod balloon;
#[cfg(not(windows))]
mod desktop;
mod front;
mod opened;

pub use front::is_minimized;
use front::in_front;
use opened::Opened;

/// Nobody walks away from an answer that comes sooner than this.
const LONG: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Done,
    /// Its result has just opened, and that says it already.
    Opened,
    /// The same, right in front of a user who was at the window. That needs no sign at all.
    Watched,
    Failed,
    /// It has used tools for long and waits for a "Continue".
    Paused,
    /// A tool waits for Allow or Deny. That stops everything, so it is told at once.
    Asking,
}

impl Reason {
    fn words(self) -> &'static str {
        match self {
            Reason::Done | Reason::Opened | Reason::Watched => "The answer is ready",
            Reason::Paused => "The model paused and wants to continue",
            Reason::Failed => "The model could not answer",
            Reason::Asking => "A tool is waiting for your permission",
        }
    }

    /// More than the light in the taskbar.
    fn shows(self) -> bool {
        !matches!(self, Reason::Opened | Reason::Watched)
    }

    fn matters(self, after: Duration) -> bool {
        match self {
            Reason::Asking => true,
            Reason::Watched => false,
            _ => after >= LONG,
        }
    }
}

pub struct Notify {
    /// Notifications are wanted. The taskbar lights up either way.
    pub on: bool,
    asked: Instant,
    opened: Opened,
}

impl Default for Notify {
    fn default() -> Self {
        Self { on: true, asked: Instant::now(), opened: Opened::Nothing }
    }
}

impl Notify {
    pub fn new_question(&mut self) {
        // `opened` stays: a message that waited is answered while the user still looks at the page.
        self.asked = Instant::now();
    }

    fn wants(&self, reason: Reason) -> bool {
        reason.matters(self.asked.elapsed())
    }

    /// An answer that ends behind its own page is not one that ends while the user is away.
    fn as_seen(&self, reason: Reason) -> Reason {
        match reason {
            Reason::Done if self.opened.covers(Instant::now()) => Reason::Opened,
            other => other,
        }
    }
}

/// AnviLLM is about to open a file, and its program comes in front. Returns what is left to tell if
/// the answer ends with this. That is settled now, whatever the window reports about its focus afterwards.
pub fn opens_file(ui: &AppWindow, app: &Shared) -> Reason {
    let here = in_front(ui);
    let now = Instant::now();
    let opened = &mut app.borrow_mut().notify.opened;
    opened.opens(here, now);
    match here || opened.covers(now) {
        true => Reason::Watched,
        false => Reason::Opened,
    }
}

/// The window gets the focus or loses it.
pub fn focus(app: &Shared, gained: bool) {
    // During other work of the window nothing opens.
    if let Ok(mut app) = app.try_borrow_mut() {
        app.notify.opened.focus(gained, Instant::now());
    }
}

/// Does nothing while the user has the window in front.
pub fn tell(ui: &AppWindow, app: &Shared, reason: Reason) {
    let app = app.borrow();
    let reason = app.notify.as_seen(reason);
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

#[cfg(not(windows))]
fn show(_ui: &AppWindow, title: &str, text: &str) {
    desktop::show(title, text);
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
            true => "Notifications are on. They only appear when AnviLLM is in the background".to_owned(),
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
        assert!(!Reason::Watched.matters(LONG * 100) && !Reason::Watched.shows());
    }

    #[test]
    fn only_the_end_is_said_by_the_file_itself() {
        let now = Instant::now();
        let mut notify = Notify::default();
        notify.opened.opens(true, now);
        notify.opened.focus(false, now);
        assert_eq!(notify.as_seen(Reason::Done), Reason::Opened);
        for reason in [Reason::Asking, Reason::Paused, Reason::Failed] {
            assert_eq!(notify.as_seen(reason), reason, "the user has to know");
        }
        notify.new_question();
        assert_eq!(notify.as_seen(Reason::Done), Reason::Opened, "a message that waited");
        notify.opened = Opened::Nothing;
        assert_eq!(notify.as_seen(Reason::Done), Reason::Done);
    }
}
