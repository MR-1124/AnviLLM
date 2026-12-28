//! `edit_file`: replaces one piece of a text, or says exactly why it can't.
//!
//! First the piece has to be there letter for letter. If it is not, [`loose`] accepts other spaces,
//! and only when a single place fits. If that fails as well, [`closest`] shows the model what the
//! file really has there.

mod closest;
mod loose;

/// The new text, and what the model should know about how its piece was found.
#[derive(Debug, PartialEq)]
pub struct Edited {
    pub text: String,
    pub note: Option<String>,
}

pub fn edit(text: &str, old: &str, new: &str) -> Result<Edited, String> {
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    if old.is_empty() {
        return Err("old_string is empty. To add text, use write_file with mode append.".to_owned());
    }
    let places: Vec<_> = text.match_indices(&old).map(|(at, _)| line_at(text, at)).collect();
    match places.as_slice() {
        [_] => Ok(Edited { text: text.replacen(&old, &new, 1), note: None }),
        [] => match loose::edit(text, &old, &new) {
            loose::Found::Edited(edited) => Ok(edited),
            loose::Found::Many(lines) => Err(format!(
                "old_string is not in the file exactly like this, and with other spaces it fits {}. \
                 Add more lines around it.",
                times(&lines)
            )),
            loose::Found::No => Err(closest::explain(text, &old)),
        },
        many => Err(format!("old_string is there {}. Add more lines around it.", times(many))),
    }
}

fn times(lines: &[usize]) -> String {
    let first: Vec<_> = lines.iter().take(8).map(usize::to_string).collect();
    format!("{} times, at lines {}", lines.len(), first.join(", "))
}

fn line_at(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// A line without the spaces around it, and with one space for several.
fn plain(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}
