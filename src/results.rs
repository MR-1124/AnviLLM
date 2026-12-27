//! Shows what the model has made, in the computer's own programs: by itself when an answer is
//! finished, or after a click on "Open" in the chat. When the model may do so, and what it is
//! told, is in `src/tools/opening.rs`.

use std::path::{Path, PathBuf};

use slint::ComponentHandle;

use crate::app::Shared;
use crate::notify::Reason;
use crate::tools::{self, Activity, Opening, State, OPEN_FILE};
use crate::transcript::Message;
use crate::{exchange, menus, notify, AppWindow};

/// What the model wanted to show during an answer: the last one, once.
fn wanted(answer: &[Message]) -> Option<&str> {
    let calls = answer.iter().flat_map(|message| &message.tools);
    calls.filter(|activity| activity.state == State::Done).filter_map(shown).last()
}

fn shown(activity: &Activity) -> Option<&str> {
    let call = activity.call.as_ref().ok().filter(|call| call.tool.name == OPEN_FILE)?;
    call.get("path").filter(|path| tools::is_looked_at(path))
}

/// The answer on screen is finished. With "Ask" its files were opened as soon as that was allowed.
///
/// Returns what is left to tell when something opens right now. While the window is minimized it
/// waits, and the end of the answer is told as always.
pub fn finished(ui: &AppWindow, app: &Shared) -> Option<Reason> {
    if tools::opening() != Opening::Auto || app.borrow().model.simulated() {
        return None;
    }
    let file = {
        let app = app.borrow();
        let messages = &app.chats[app.current].messages;
        let Some(last) = messages.len().checked_sub(1) else {
            return None;
        };
        let path = wanted(&messages[exchange::around(messages, last)]);
        path.zip(app.folder()).map(|(path, folder)| tools::find_to_open(&folder, path))
    };
    match file {
        Some(Ok(file)) => {
            // Nothing jumps up while the user is busy elsewhere. The notification comes first.
            if notify::is_minimized(ui) {
                app.borrow_mut().result = Some(file);
                return None;
            }
            // Asked first: the program takes the front.
            let left = notify::opens_file(ui, app);
            launch(ui, file);
            Some(left)
        }
        Some(Err(problem)) => {
            menus::say(ui, app, &problem);
            None
        }
        None => None,
    }
}

/// Called while tools run. One of them may be opening a file right now.
pub fn tools_run(ui: &AppWindow, app: &Shared) {
    let opens = {
        let app = app.borrow();
        let last = app.chats[app.current].messages.last();
        last.is_some_and(|message| message.tools.iter().any(opens_now))
    };
    if opens {
        notify::opens_file(ui, app);
    }
}

fn opens_now(activity: &Activity) -> bool {
    let call = activity.call.as_ref().ok().filter(|call| call.tool.name == OPEN_FILE);
    let path = call.and_then(|call| call.get("path"));
    activity.state == State::Running && path.is_some_and(|path| !tools::opens_later(path))
}

/// The window is in front again, after a click on the notification or in the taskbar.
pub fn user_is_back(ui: &AppWindow, app: &Shared) {
    // During other work of the window there is nothing to open yet.
    let file = app.try_borrow_mut().ok().and_then(|mut app| app.result.take());
    if let Some(file) = file {
        launch(ui, file);
    }
}

/// A click on "Open" beside a file.
pub fn open(ui: &AppWindow, app: &Shared, (message, call): (usize, usize)) {
    let file = {
        let app = app.borrow();
        let activity = app.chats[app.current].messages.get(message).and_then(|message| message.tools.get(call));
        activity.and_then(made).zip(app.folder()).map(|(path, folder)| tools::find_to_open(&folder, path))
    };
    match file {
        Some(Ok(file)) => launch(ui, file),
        Some(Err(problem)) => menus::say(ui, app, &problem),
        None => {}
    }
}

/// Whether "Open" stands beside this call: once for each file of a finished answer, where it was
/// changed last.
pub fn has_button(messages: &[Message], (message, call): (usize, usize), streaming: bool) -> bool {
    let Some(path) = made(&messages[message].tools[call]) else {
        return false;
    };
    let end = exchange::around(messages, message).end;
    if streaming && end == messages.len() {
        return false;
    }
    let rest = messages[message].tools[call + 1..].iter();
    let after = messages[message + 1..end].iter().flat_map(|message| &message.tools);
    !rest.chain(after).filter_map(made).any(|later| same_file(later, path))
}

/// The model writes the same path in more than one way.
fn same_file(one: &str, other: &str) -> bool {
    fn parts(path: &str) -> impl Iterator<Item = &str> {
        // From the end, where paths differ most.
        path.rsplit(['/', '\\']).filter(|part| !part.is_empty() && *part != ".")
    }
    parts(one).eq(parts(other))
}

/// A file in the chat that can have the button. Programs can't: a click could be a slip.
fn made(activity: &Activity) -> Option<&str> {
    let call = activity.call.as_ref().ok().filter(|call| call.tool.changes_files)?;
    let whole = call.get("part").is_none_or(|part| part == "last");
    call.get("path").filter(|path| whole && activity.state == State::Done && tools::is_looked_at(path))
}

/// A browser that isn't running yet can take seconds, so this doesn't wait for it.
fn launch(ui: &AppWindow, file: PathBuf) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if let Err(problem) = tools::launch(&file) {
            let name = Path::new(&file).file_name().unwrap_or_default().to_string_lossy();
            let text = format!("{name} could not be opened: {problem}");
            let _ = weak.upgrade_in_event_loop(move |ui| ui.invoke_say(text.into()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::Call;

    fn done(tool: &str, path: &str) -> Activity {
        let call = Call::known(tool, vec![("path".to_owned(), path.to_owned())]).unwrap();
        Activity { state: State::Done, ..Activity::new(Ok(call)) }
    }

    #[test]
    fn the_last_one_opens_once() {
        let message = |tools| Message { tools, ..Message::default() };
        let mut answer = vec![
            message(vec![done("write_file", "a.html"), done("open_file", "a.html")]),
            message(vec![done("open_file", "b.html"), done("open_file", "game.exe")]),
            message(vec![]),
        ];
        assert_eq!(wanted(&answer), Some("b.html"));
        answer[1].tools[0].state = State::Failed;
        assert_eq!(wanted(&answer), Some("a.html"));
        assert_eq!(wanted(&answer[1..]), None);
    }

    #[test]
    fn a_file_opens_only_while_its_tool_runs() {
        let activity = |state| Activity { state, ..done("open_file", "game.exe") };
        assert!(opens_now(&activity(State::Running)));
        assert!(!opens_now(&activity(State::Asking)) && !opens_now(&activity(State::Done)));
        assert!(!opens_now(&Activity { state: State::Running, ..done("read_file", "a.html") }));
    }

    #[test]
    fn each_file_has_one_button_at_its_last_change() {
        let message = |tools| Message { tools, ..Message::default() };
        let edit = |path| done("edit_file", path);
        let mut chat = vec![
            Message::user("Make it warmer"),
            message(vec![edit("a.html"), edit("./a.html"), edit("b.html")]),
            message(vec![edit("a.html"), edit("a.html"), done("verify_file", "a.html")]),
            message(vec![]),
        ];
        let buttons = |chat: &[Message], streaming| -> Vec<(usize, usize)> {
            let calls = chat.iter().enumerate().flat_map(|(at, message)| (0..message.tools.len()).map(move |call| (at, call)));
            calls.filter(|at| has_button(chat, *at, streaming)).collect()
        };
        assert_eq!(buttons(&chat, false), [(1, 2), (2, 1)]);
        assert_eq!(buttons(&chat, true), [], "not before the answer is done");
        // An edit that failed changed nothing.
        chat[2].tools[1].state = State::Failed;
        assert_eq!(buttons(&chat, false), [(1, 2), (2, 0)]);
        // The next answer has a button of its own, and doesn't take this one away.
        chat.extend([Message::user("More"), message(vec![edit("a.html")])]);
        assert_eq!(buttons(&chat, true), [(1, 2), (2, 0)]);
        assert_eq!(buttons(&chat, false), [(1, 2), (2, 0), (5, 0)]);
    }

    #[test]
    fn only_finished_files_get_a_button() {
        assert_eq!(made(&done("edit_file", "a.html")), Some("a.html"));
        for (tool, path) in [("write_file", "a.bat"), ("write_file", "a.rs"), ("read_file", "a.html")] {
            assert_eq!(made(&done(tool, path)), None, "{path}");
        }
        assert_eq!(made(&Activity { state: State::Denied, ..done("write_file", "a.html") }), None);
        let arguments = [("path", "a.html"), ("part", "more")].map(|(name, value)| (name.to_owned(), value.to_owned()));
        let part = Activity::new(Ok(Call::known("write_file", arguments.to_vec()).unwrap()));
        assert_eq!(made(&Activity { state: State::Done, ..part }), None);
    }
}
