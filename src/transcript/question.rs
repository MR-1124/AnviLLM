//! The question before a tool may run. A long change starts with its first lines, and the buttons
//! stay in view while the rest is read.

use super::tools::{with_count, Part, Place};
use super::{Message, Role, Transcript};
use crate::files::File;
use crate::tools::{lasting, Activity, Call, Lasting, State};

/// Lines of a long change that show at first.
const FIRST: usize = 8;
/// Hiding fewer lines than this is not worth a click.
const WORTH_HIDING: usize = 4;
const BUTTONS: f32 = 32.0;
/// Around the buttons while they stand still.
const SPACE: f32 = 10.0;

impl Transcript {
    pub(super) fn put_question(&mut self, index: &mut usize, message: usize, call: usize, messages: &[Message]) {
        let activity = &messages[message].tools[call];
        self.put(index, message, Role::Question, &with_count(activity), Vec::new());
        let count = activity.changes.len();
        if count < FIRST + WORTH_HIDING {
            self.put_changes(index, message, &activity.changes, count);
        } else {
            let place = Place { message, call, part: Part::Question };
            let open = self.toggled.contains(&place);
            self.put_changes(index, message, &activity.changes, if open { count } else { FIRST });
            let label = match open {
                true => format!("Show only the first {FIRST} lines"),
                false => format!("Show all {count} lines · {} hidden", count - FIRST),
            };
            self.put(index, message, Role::More { place, open }, &label, Vec::new());
        }
        let lasting = activity.call.as_ref().map_or(Lasting::Never, |call| lasting(call, holds_files(messages)));
        let for_chat = matches!(lasting, Lasting::Reading | Lasting::Same);
        self.put(index, message, Role::Buttons { for_chat }, hint(lasting), Vec::new());
    }

    /// Where the buttons stand still at the end of the view, when their own place is below it and
    /// their question is not.
    pub(super) fn pinned(&self, view_end: f32) -> Option<f32> {
        let at = self.blocks.iter().rposition(|block| matches!(block.role, Role::Buttons { .. }))?;
        let question = self.blocks[..at].iter().rfind(|block| block.role == Role::Question)?;
        let y = view_end - BUTTONS - SPACE;
        (self.blocks[at].y > y && question.y + question.height < y - SPACE).then_some(y)
    }

    /// The end of what is drawn above the buttons.
    pub(super) fn end_above(y: f32) -> f32 {
        y - SPACE
    }

    /// Put the buttons somewhere else, and give where they were.
    pub(super) fn move_buttons(&mut self, y: f32) -> f32 {
        let mut before = y;
        if let Some(block) = self.blocks.iter_mut().rfind(|block| matches!(block.role, Role::Buttons { .. })) {
            before = block.y;
            block.text_at.1 += y - block.y;
            block.y = y;
        }
        before
    }
}

/// The keys, and why it may ask again.
fn hint(lasting: Lasting) -> &'static str {
    match lasting {
        Lasting::Reading => "Ctrl+Enter allows once, Ctrl+Shift+Enter allows all reading in this chat",
        Lasting::Same => "Ctrl+Enter allows once, Ctrl+Shift+Enter allows it for this chat",
        Lasting::Never => "Ctrl+Enter allows, Esc denies. This asks every time",
        Lasting::Untrusted => "Ctrl+Enter allows, Esc denies. It asks every time, because this chat has content from outside",
    }
}

/// The user added something from outside, or a tool of another program has answered, and text in it could
/// try to steer the model. Pictures of the model's own pages are not from outside.
pub fn holds_files(messages: &[Message]) -> bool {
    let mut added = messages.iter().filter(|message| message.check.is_none());
    added.any(|message| !message.pictures.is_empty() || message.files.iter().any(File::is_from_outside) || message.tools.iter().any(Activity::from_outside))
}

/// What "Allow for this chat" does for the call that is asked about. `None` when nothing is.
pub fn asked_lasting(messages: &[Message]) -> Option<Lasting> {
    let activity = messages.last()?.tools.iter().find(|activity| activity.state == State::Asking)?;
    let call: &Call = activity.call.as_ref().ok()?;
    Some(lasting(call, holds_files(messages)))
}

/// A question stands in the chat, so nothing moves until the user answers.
pub fn is_asked(messages: &[Message]) -> bool {
    messages.last().is_some_and(|message| message.tools.iter().any(|activity| activity.state == State::Asking))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{parse, Change, Line};
    use crate::transcript::Action;

    fn asking(lines: usize) -> Vec<Message> {
        let call = "<tool_call>\n<function=write_file>\n<parameter=path>\na.html\n</parameter>\n<parameter=content>\nx\n</parameter>\n</function>\n</tool_call>";
        let mut activity = Activity::new(parse(call, true).calls.remove(0));
        activity.state = State::Asking;
        let line = |number| Line { change: Change::Added, number: Some(number), text: format!("line {number}") };
        activity.changes = (1..=lines).map(line).collect();
        vec![Message::user("Write it"), Message { tools: vec![activity], ..Message::default() }]
    }

    #[test]
    fn a_long_change_starts_folded_with_its_buttons_in_view() {
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.set_width(800.0);
        let mut chat = asking(400);
        transcript.update(&chat, true);
        let words = |transcript: &Transcript| transcript.blocks.iter().map(|block| block.text.clone()).collect::<Vec<_>>();
        let folded = words(&transcript);
        assert!(folded[1].ends_with("a.html · +400"), "{folded:?}");
        assert_eq!((folded[2].lines().count(), folded[3].as_str()), (8, "Show all 400 lines · 392 hidden"));
        assert!(transcript.height() < 600.0 && transcript.pinned(600.0).is_none());

        let Some(Action::Fold(place)) = transcript.action(3, 0) else {
            panic!("no fold");
        };
        transcript.fold(place);
        transcript.update(&chat, true);
        assert_eq!(words(&transcript)[2].lines().count(), 400, "every line, also past the usual limit");
        let y = transcript.pinned(600.0).unwrap();
        transcript.visible(20.0, 600.0);
        let shown = transcript.visible(0.0, 600.0);
        assert!(shown.chips.iter().filter(|chip| chip.style > 0).all(|chip| chip.y == y));
        assert!(shown.runs.iter().all(|run| run.y < y || run.text.starts_with("Ctrl")), "no text below the buttons");
        assert!(shown.runs.len() < 100, "only what is in view");

        chat[1].tools[0].state = State::Done;
        transcript.update(&chat, true);
        assert_eq!(words(&transcript).len(), 2, "one line after the answer");
    }

    #[test]
    fn a_short_change_shows_whole() {
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.update(&asking(11), true);
        assert!(!transcript.blocks.iter().any(|block| matches!(block.role, Role::More { .. })));
    }

    #[test]
    fn the_button_is_only_there_when_it_helps() {
        let ask = |call: &str, files: bool| {
            let call = format!("<tool_call>\n{call}\n</function>\n</tool_call>");
            let mut activity = Activity::new(parse(&call, true).calls.remove(0));
            activity.state = State::Asking;
            let mut question = Message::user("Look");
            if files {
                question.files = vec![crate::files::File { name: "a.txt".into(), ..Default::default() }];
            }
            let chat = [question, Message { tools: vec![activity], ..Message::default() }];
            let mut transcript = Transcript::new(parley::FontContext::new());
            transcript.update(&chat, true);
            let block = transcript.blocks.last().unwrap();
            (block.role == Role::Buttons { for_chat: true }, block.text.clone(), asked_lasting(&chat).unwrap())
        };
        let read = "<function=list_dir>\n<parameter=path>\n.\n</parameter>";
        let cargo = "<function=run_command>\n<parameter=argv>\n[\"cargo\", \"test\"]\n</parameter>";
        let git = "<function=run_command>\n<parameter=argv>\n[\"git\", \"log\"]\n</parameter>";
        for (call, files, button, lasting) in [
            (read, false, true, Lasting::Reading),
            (git, false, true, Lasting::Same),
            (cargo, false, false, Lasting::Never),
            (read, true, false, Lasting::Untrusted),
        ] {
            let (shown, text, found) = ask(call, files);
            assert_eq!((shown, found), (button, lasting), "{call}");
            assert_eq!(text.contains("every time"), !button);
        }
    }
}
