//! A page that AnviLLM opens takes the front, and the window loses the focus by that. The user has
//! not gone anywhere, so the end of such an answer needs no notification.

use std::time::{Duration, Instant};

/// A browser that isn't running yet needs this long to come in front. A window that loses the
/// focus later lost it to the user.
const COMES_UP: Duration = Duration::from_secs(8);
/// An answer that goes on for longer after the page is worth a notification again.
const STILL_LOOKING: Duration = Duration::from_secs(60);

/// What the last file that was opened did to the window, during one answer.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Opened {
    /// Nothing was opened, the user was elsewhere already, or has been back since.
    #[default]
    Nothing,
    /// Opened while the user was here. The window may lose the focus any moment.
    Coming(Instant),
    /// It took the front.
    InFront(Instant),
}

impl Opened {
    /// Right before a file is opened, or while that is under way.
    pub fn opens(&mut self, user_is_here: bool, now: Instant) {
        // A second page over the first one: the user is still looking.
        *self = match *self {
            _ if user_is_here => Self::Coming(now),
            Self::InFront(at) if now.duration_since(at) < STILL_LOOKING => Self::InFront(now),
            before => before,
        };
    }

    pub fn focus(&mut self, gained: bool, now: Instant) {
        *self = match *self {
            Self::Coming(at) if !gained && now.duration_since(at) < COMES_UP => Self::InFront(at),
            // The focus can go back and forth while a browser starts.
            Self::Coming(at) | Self::InFront(at) if gained && now.duration_since(at) < COMES_UP => Self::Coming(at),
            _ => Self::Nothing,
        };
    }

    /// The window is only behind because of the file.
    pub fn covers(self, now: Instant) -> bool {
        matches!(self, Self::InFront(at) if now.duration_since(at) < STILL_LOOKING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_secs(2);

    #[test]
    fn a_page_over_the_window_is_no_leaving() {
        let start = Instant::now();
        let mut opened = Opened::default();
        opened.opens(true, start);
        assert!(!opened.covers(start), "the window is still in front itself");
        opened.focus(false, start + SOON);
        // Longer than the 10 seconds after which an answer is told.
        assert!(opened.covers(start + SOON * 10));
        assert!(!opened.covers(start + STILL_LOOKING));
        // The user looks at the chat again and then goes elsewhere.
        opened.focus(true, start + COMES_UP);
        opened.focus(false, start + COMES_UP + SOON);
        assert!(!opened.covers(start + COMES_UP + SOON));
    }

    #[test]
    fn the_focus_may_flicker_while_a_browser_starts() {
        let start = Instant::now();
        let mut opened = Opened::default();
        opened.opens(true, start);
        for (at, gained) in [(1, false), (2, true), (3, false)] {
            opened.focus(gained, start + Duration::from_secs(at));
        }
        assert!(opened.covers(start + SOON * 10));
    }

    #[test]
    fn a_user_who_was_elsewhere_is_told() {
        let start = Instant::now();
        let mut opened = Opened::default();
        opened.opens(false, start);
        opened.focus(false, start + SOON);
        assert!(!opened.covers(start + SOON));
    }

    #[test]
    fn who_leaves_long_after_the_page_is_told() {
        let start = Instant::now();
        let mut opened = Opened::default();
        opened.opens(true, start);
        opened.focus(false, start + COMES_UP);
        assert!(!opened.covers(start + COMES_UP));
    }

    #[test]
    fn a_second_page_over_the_first_counts_too() {
        let start = Instant::now();
        let mut opened = Opened::default();
        opened.opens(true, start);
        opened.focus(false, start + SOON);
        opened.opens(false, start + STILL_LOOKING / 2);
        assert!(opened.covers(start + STILL_LOOKING));
    }
}
