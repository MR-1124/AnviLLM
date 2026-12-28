//! The menu of the shield under the message box: when tools ask. Shift+Tab goes through the same
//! modes without it.

use super::actions::Action;
use super::{entry, heading, show, Entry, Kind, Menu};
use crate::app::{App, Shared};
use crate::tools::Mode;
use crate::AppWindow;

pub(super) fn entries(app: &App) -> Vec<Entry> {
    let approvals = &app.tooling.approvals;
    let mut entries = vec![heading("When tools ask for permission")];
    entries.extend(Mode::ALL.map(|mode| Entry {
        checked: mode == approvals.mode,
        ..entry(mode.label(), mode.explanation(approvals.untrusted), Action::Mode(mode))
    }));
    entries
}

/// Shift+Tab also works while the menu is open, and the check mark follows.
pub fn mode_changed(ui: &AppWindow, app: &Shared) {
    if app.borrow().menu.as_ref().is_some_and(|menu| menu.kind == Kind::Mode) {
        let menu = Menu::new(Kind::Mode, app);
        show(ui, app, Some(menu));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{build, Contents};

    #[test]
    fn the_mode_in_use_is_checked_and_comes_first_with_enter() {
        let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
        for mode in Mode::ALL {
            app.borrow_mut().tooling.approvals.mode = mode;
            let menu = Menu::new(Kind::Mode, &app);
            let checked: Vec<_> = menu.entries.iter().filter(|entry| entry.checked).collect();
            assert_eq!(checked.len(), 1);
            assert!(checked[0].text == mode.label() && checked[0].action == Some(Action::Mode(mode)));
            // Enter changes nothing until another line is chosen.
            assert!(menu.entries[menu.at] == *checked[0]);
        }
    }

    #[test]
    fn an_added_file_changes_what_auto_does() {
        assert_ne!(Mode::Auto.explanation(true), Mode::Auto.explanation(false));
        assert_eq!(Mode::Yolo.explanation(true), Mode::Yolo.explanation(false));
    }
}
