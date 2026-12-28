//! Tells the model about tools that came while a chat was open. The list at the start of the chat has
//! them, but a model that has said there that a tool is missing believes its own words more.
//!
//! Each question keeps the names of the programs whose tools were there. A question with one that was
//! not there at the question before gets a line about it. So the chat reads the same every time it is
//! sent, also after a restart.

use crate::app::App;
use crate::tools::added::{self, BETWEEN};
use crate::transcript::Message;

/// So many tools of one program are named. The model finds the others in its list.
const MOST: usize = 20;

impl App {
    /// The last message is about to go to the model.
    pub fn note_programs(&mut self) {
        note(&mut self.chats[self.current].messages);
    }
}

fn note(messages: &mut [Message]) {
    if let Some(last) = messages.last_mut().filter(|message| message.from_user) {
        last.programs = programs();
    }
}

fn programs() -> Vec<String> {
    let mut programs: Vec<String> = Vec::new();
    for (program, _) in added::offered().iter().filter_map(|tool| tool.name.split_once(BETWEEN)) {
        if !programs.iter().any(|known| known == program) {
            programs.push(program.to_owned());
        }
    }
    programs
}

/// Write it into the messages that go to the model. The user's own words stay as they are.
pub fn add_new(messages: &mut [Message]) {
    // The first question has nothing before it that could be wrong now.
    let mut known: Option<Vec<String>> = None;
    for message in messages.iter_mut().filter(|message| message.from_user) {
        let now = message.programs.clone();
        if let Some(known) = known {
            let names: Vec<_> = now.iter().filter(|program| !known.contains(program)).flat_map(|program| names(program)).collect();
            if !names.is_empty() {
                let told = format!("[The user has added tools since your last answer. You can use them now: {}.]", names.join(", "));
                message.text = format!("{told}\n\n{}", message.text).trim_end().to_owned();
            }
        }
        known = Some(now);
    }
}

/// The names of its tools, as far as it still offers any.
fn names(program: &str) -> Vec<&'static str> {
    let of_it = |tool: &&crate::tools::Tool| tool.name.split_once(BETWEEN).is_some_and(|(name, _)| name == program);
    added::offered().into_iter().filter(of_it).map(|tool| tool.name).take(MOST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::added::Offer;

    fn offer(names: &[&str]) {
        let one = |name: &&str| Offer { name: (*name).to_owned(), description: String::new(), parameters: Vec::new() };
        added::offer(names.iter().map(one).collect());
    }

    fn ask(chat: &mut Vec<Message>, text: &str) -> Vec<String> {
        chat.push(Message::user(text));
        note(chat);
        let mut sent = chat.clone();
        chat.push(Message { text: "I have no such tool.".to_owned(), ..Message::default() });
        add_new(&mut sent);
        sent.into_iter().filter(|message| message.from_user).map(|message| message.text).collect()
    }

    #[test]
    fn tools_that_came_in_the_middle_are_named_once() {
        let mut chat = Vec::new();
        assert_eq!(ask(&mut chat, "Echo"), ["Echo"]);
        offer(&["everything__echo", "everything__get-sum"]);
        let sent = ask(&mut chat, "Again");
        assert!(sent[1].starts_with("[The user has added tools") && sent[1].contains(": everything__echo, everything__get-sum.]"));
        assert!(sent[1].ends_with("\n\nAgain"));
        assert_eq!(chat[2].text, "Again", "the user's words stay as they are");
        let later = ask(&mut chat, "And now?");
        assert_eq!(later, [sent[0].as_str(), &sent[1], "And now?"], "what was sent before stays the same");
        offer(&["everything__echo", "blender__look"]);
        assert!(ask(&mut chat, "Look")[3].contains("now: blender__look.]"));
        // Another chat, with everything there from the start.
        assert_eq!(ask(&mut Vec::new(), "Echo"), ["Echo"]);
        offer(&[]);
        assert_eq!(ask(&mut chat, "Bye"), ["Echo", "Again", "And now?", "Look", "Bye"], "nothing is said about tools that are gone");
    }
}
