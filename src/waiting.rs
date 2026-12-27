//! The message that waits while a reply is written. It is sent as soon as the reply is done.

use crate::app::Shared;
use crate::attaching::{self, Item};
use crate::AppWindow;

pub struct Waiting {
    pub text: String,
    pub items: Vec<Item>,
}

/// Keep a message for later. A second one is added to the first.
pub fn keep(ui: &AppWindow, app: &Shared, text: &str) {
    {
        let app = &mut *app.borrow_mut();
        let items = app.attached.take();
        let text = text.trim();
        if text.is_empty() && items.is_empty() {
            return;
        }
        match &mut app.waiting {
            Some(waiting) => {
                waiting.text = join(&waiting.text, text);
                waiting.items.extend(items);
            }
            None => app.waiting = Some(Waiting { text: text.to_owned(), items }),
        }
    }
    attaching::show(ui, app);
    show(ui, app);
}

pub fn take(ui: &AppWindow, app: &Shared) -> Option<Waiting> {
    let waiting = app.borrow_mut().waiting.take();
    show(ui, app);
    waiting
}

/// Back into the message box, before what is there. Nothing is sent after a stop unless the
/// user sends it.
pub fn give_back(ui: &AppWindow, app: &Shared) {
    let Some(waiting) = take(ui, app) else {
        return;
    };
    app.borrow_mut().attached.put_back(waiting.items);
    attaching::show(ui, app);
    let text = join(&waiting.text, &ui.invoke_input_text());
    ui.invoke_put_text(text.into());
}

fn show(ui: &AppWindow, app: &Shared) {
    let app = app.borrow();
    ui.set_waiting(app.waiting.as_ref().map(label).unwrap_or_default().into());
}

/// One line, however long the message is.
fn label(waiting: &Waiting) -> String {
    let words: Vec<_> = waiting.text.split_whitespace().take(40).collect();
    match (words.is_empty(), waiting.items.len()) {
        (false, 0) => words.join(" "),
        (true, 1) => "1 file".to_owned(),
        (true, count) => format!("{count} files"),
        (false, 1) => format!("{} · 1 file", words.join(" ")),
        (false, count) => format!("{} · {count} files", words.join(" ")),
    }
}

fn join(first: &str, second: &str) -> String {
    match (first.trim(), second.trim()) {
        ("", only) | (only, "") => only.to_owned(),
        (first, second) => format!("{first}\n\n{second}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_joined_and_shown_in_one_line() {
        assert_eq!(join("a\n", ""), "a");
        assert_eq!(join("", "b"), "b");
        let waiting = Waiting { text: join("a", "b"), items: Vec::new() };
        assert_eq!(waiting.text, "a\n\nb");
        assert_eq!(label(&waiting), "a b");
    }
}
