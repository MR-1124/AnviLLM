//! Tool calls in the chat: a quiet line for each, several in a row folded into one, changes to
//! files as red and green lines.

use super::{Message, Role, Transcript};
use crate::results::has_button;
use crate::tools::{Activity, Change, Line, State};

/// From this many finished calls in a row, they share one line.
const FOLD_FROM: usize = 3;
/// More than this is left out of the chat.
const MOST_LINES: usize = 200;

/// Where a line belongs: its message and call, and what it folds.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place {
    pub(super) message: usize,
    pub(super) call: usize,
    pub(super) part: Part,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Part {
    /// What a call did.
    Call,
    /// This call and the ones after it.
    Group,
    /// What a call would do.
    Question,
    /// A file of the user, where `call` counts the files, and all the lines of a long one.
    File,
    WholeFile,
    /// The files that an answer has changed.
    Changed,
    /// What the hidden browser saw.
    Check,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mark {
    Working,
    Done,
    Failed,
    /// Denied or stopped.
    Left,
}

#[derive(Clone, PartialEq)]
pub(super) struct ToolLine {
    pub(super) place: Place,
    pub(super) mark: Mark,
    /// Whether its details are shown. `None` when there are none.
    pub(super) open: Option<bool>,
    /// Part of an unfolded group.
    pub(super) inside: bool,
    /// "Open" stands beside it.
    pub(super) file: bool,
}

/// Finished calls that may still be folded, as message and call.
pub(super) type Group = Vec<(usize, usize)>;

impl ToolLine {
    pub(super) fn inset(&self) -> f32 {
        if self.inside { 40.0 } else { 22.0 }
    }
}

impl Mark {
    fn of(state: State) -> Self {
        match state {
            State::Done => Self::Done,
            State::Failed => Self::Failed,
            State::Denied | State::Stopped => Self::Left,
            State::Waiting | State::Running | State::Asking => Self::Working,
        }
    }

    /// Path in a field of 16 by 16.
    pub(super) fn shape(self, spin: usize) -> String {
        match self {
            Self::Done => "M 3.5 8.5 L 6.5 11.5 L 12.5 5".to_owned(),
            Self::Failed => "M 4.5 4.5 L 11.5 11.5 M 11.5 4.5 L 4.5 11.5".to_owned(),
            Self::Left => "M 4 8 L 12 8".to_owned(),
            Self::Working => {
                let at = |step: f32| {
                    let angle = (spin as f32 + step) * std::f32::consts::TAU / 12.0;
                    format!("{:.2} {:.2}", 8.0 + 5.0 * angle.cos(), 8.0 + 5.0 * angle.sin())
                };
                format!("M {} A 5 5 0 1 1 {}", at(0.0), at(8.0))
            }
        }
    }
}

impl Transcript {
    /// The calls of one message. Finished ones wait in `group` for what comes after them.
    pub(super) fn put_tools(
        &mut self,
        index: &mut usize,
        number: usize,
        messages: &[Message],
        group: &mut Group,
    ) {
        for (at, activity) in messages[number].tools.iter().enumerate() {
            if activity.reaction().is_some() || activity.state == State::Waiting {
                continue;
            }
            let asking = activity.state == State::Asking;
            let running = activity.state == State::Running;
            if !asking && !running && !activity.changes_files() {
                group.push((number, at));
                continue;
            }
            self.put_group(index, group, messages);
            if asking {
                self.put_question(index, number, at, messages);
            } else {
                self.put_call(index, (number, at), messages, false);
            }
        }
        if let Some(draft) = &messages[number].draft {
            self.put_group(index, group, messages);
            let place = Place { message: number, call: messages[number].tools.len(), part: Part::Call };
            let line = ToolLine { place, mark: Mark::Working, open: None, inside: false, file: false };
            self.put(index, number, Role::Tool(line), draft, Vec::new());
        }
    }

    pub(super) fn put_group(
        &mut self,
        index: &mut usize,
        group: &mut Group,
        messages: &[Message],
    ) {
        let calls = std::mem::take(group);
        let Some(&(message, call)) = calls.first() else {
            return;
        };
        let activity = |&(message, call): &(usize, usize)| &messages[message].tools[call];
        let mut inside = false;
        if calls.len() >= FOLD_FROM {
            let place = Place { message, call, part: Part::Group };
            let open = self.toggled.contains(&place);
            let failed = calls.iter().filter(|at| activity(at).state == State::Failed).count();
            let mut label = format!("Used {} tools", calls.len());
            if failed > 0 {
                label = format!("{label}, {failed} failed");
            }
            let mark = if failed == calls.len() { Mark::Failed } else { Mark::Done };
            let line = ToolLine { place, mark, open: Some(open), inside: false, file: false };
            self.put(index, message, Role::Tool(line), &label, Vec::new());
            if !open {
                return;
            }
            inside = true;
        }
        for at in &calls {
            self.put_call(index, *at, messages, inside);
        }
    }

    /// A line, and its details when they are unfolded.
    fn put_call(
        &mut self,
        index: &mut usize,
        (message, call): (usize, usize),
        messages: &[Message],
        inside: bool,
    ) {
        let activity = &messages[message].tools[call];
        let undone = activity.undo.as_ref().is_some_and(|undo| undo.undone);
        let file = !undone && has_button(messages, (message, call), self.streaming);
        let place = Place { message, call, part: Part::Call };
        let has_details = !activity.changes.is_empty() || !activity.result.is_empty();
        let open = has_details.then_some(self.toggled.contains(&place));
        let line = ToolLine { place, mark: Mark::of(activity.state), open, inside, file };
        self.put(index, message, Role::Tool(line), &with_count(activity), Vec::new());
        if open == Some(true) {
            if activity.changes.is_empty() {
                let text = shorten(activity.result.lines().map(str::to_owned).collect(), MOST_LINES);
                self.put(index, message, Role::Output, &text.join("\n"), Vec::new());
            } else {
                self.put_changes(index, message, &activity.changes, MOST_LINES);
            }
        }
    }

    pub(super) fn put_changes(&mut self, index: &mut usize, message: usize, changes: &[Line], most: usize) {
        if changes.is_empty() {
            return;
        }
        let text: Vec<_> = changes.iter().map(|line| line.text.clone()).collect();
        // A question says itself how much it hides.
        let text = if most == MOST_LINES { shorten(text, most) } else { text[..most].to_vec() };
        let mut lines: Vec<_> = changes.iter().map(|line| (line.change, line.number)).collect();
        lines.truncate(most);
        lines.resize(text.len(), (Change::Same, None));
        self.put(index, message, Role::Diff(lines), &text.join("\n"), Vec::new());
    }
}

/// "Wrote src/main.rs · +12 -3": what a change did, without its lines.
pub(super) fn with_count(activity: &Activity) -> String {
    let count = |change| activity.changes.iter().filter(|line| line.change == change).count();
    let label = activity.label();
    match (count(Change::Added), count(Change::Removed)) {
        (0, 0) => label,
        (added, 0) => format!("{label} · +{added}"),
        (0, removed) => format!("{label} · -{removed}"),
        (added, removed) => format!("{label} · +{added} -{removed}"),
    }
}

fn shorten(mut lines: Vec<String>, most: usize) -> Vec<String> {
    let more = lines.len().saturating_sub(most);
    if more > 0 {
        lines.truncate(most);
        lines.push(format!("⋯ {more} more lines"));
    }
    lines
}
