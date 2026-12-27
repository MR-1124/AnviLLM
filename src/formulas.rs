//! Formulas in answers. Models write them in LaTeX, `$\binom{8}{3} = 56$`, and the chat shows
//! simple ones as readable text, "(8 choose 3) = 56". Only what is shown changes: the saved text,
//! what the model reads and the copy button keep the LaTeX.
//!
//! A dollar sign is far more often a price or a shell variable, so anything in doubt stays as it
//! was written, and so do formulas with parts that `convert` doesn't know.

mod convert;
mod symbols;
#[cfg(test)]
mod tests;

/// Longer than this is not a simple formula.
const MOST_LETTERS: usize = 1_000;

/// The two ways to begin and end a formula, first the one on a line of its own.
const MARKS: [(&str, &str); 4] = [("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")];

#[derive(PartialEq, Debug)]
pub enum Found {
    /// No formula starts here.
    No,
    /// Its readable text, and its length in the source.
    Formula(String, usize),
    /// The rest may become a formula once more of it is written.
    Begun,
}

/// Whether a line starts a formula that may go on over several lines.
pub fn starts_block(line: &str) -> bool {
    MARKS[..2].iter().any(|(open, _)| line.starts_with(open))
}

/// Whether the formula at the start of these lines has its end.
pub fn is_closed(lines: &str) -> bool {
    MARKS[..2].iter().any(|(open, close)| lines.strip_prefix(open).is_some_and(|rest| rest.contains(close)))
}

/// Looks for a formula at the start of `rest`. `before` is the letter in front of it, and
/// `writing` says that the text may go on after its end.
pub fn at_start(rest: &str, before: Option<char>, writing: bool) -> Found {
    let Some((open, close)) = MARKS.into_iter().find(|(open, _)| rest.starts_with(open)) else {
        return if writing && rest == "\\" { Found::Begun } else { Found::No };
    };
    let body = &rest[open.len()..];
    let dollar = open == "$";
    if dollar && before.is_some_and(char::is_alphanumeric) {
        return Found::No;
    }
    let Some(end) = end_of(body, close) else {
        let begun = writing && may_become_one(body, dollar);
        return if begun { Found::Begun } else { Found::No };
    };
    let (formula, after) = (&body[..end], &body[end + close.len()..]);
    if dollar && !(ends_well(formula, after) && has_no_words(formula)) {
        return Found::No;
    }
    let short = formula.len() <= MOST_LETTERS;
    match short.then(|| convert::convert(formula)).flatten() {
        Some(text) => Found::Formula(text, open.len() + end + close.len()),
        None => Found::No,
    }
}

fn end_of(body: &str, close: &str) -> Option<usize> {
    let found = body.match_indices(close).map(|(at, _)| at);
    // `\$` is a dollar sign in the formula, and `\\]` is a new line and a bracket.
    found.into_iter().find(|&at| !body[..at].ends_with('\\'))
}

/// "$5, $10" and "$HOME/$USER" have a second dollar sign too, but not like the end of a formula.
fn ends_well(formula: &str, after: &str) -> bool {
    let next = after.chars().next();
    let next_is_apart = !next.is_some_and(|next| next.is_alphanumeric() || next == '_') || after.starts_with("th");
    let spaced = formula.starts_with(char::is_whitespace) || formula.ends_with(char::is_whitespace);
    next_is_apart && !spaced && !formula.ends_with(['-', '/', ',', '+', ':', '.', '('])
}

/// Text between two dollar signs has words. A formula has them only beside LaTeX commands.
fn has_no_words(formula: &str) -> bool {
    let has_command = formula.contains('\\');
    let known = |letter: char| letter.is_ascii_alphanumeric() || " +-*/=<>()[]{}|!,.^_'~%".contains(letter);
    let words = formula.split(|letter: char| !letter.is_ascii_alphabetic());
    has_command || (formula.chars().all(known) && words.map(str::len).all(|length| length < 3))
}

/// Judges a formula without its end. "$5" waits for the next word, "$5 for" is a price.
fn may_become_one(body: &str, dollar: bool) -> bool {
    let two_letters = || body.split(|letter: char| !letter.is_ascii_alphabetic()).any(|word| word.len() > 1);
    let like_one = body.contains(['\\', '^']) || !two_letters();
    let closed_badly = dollar && end_of(body, "$").is_some();
    body.len() <= MOST_LETTERS && !body.contains('`') && !closed_badly && (!dollar || (like_one && !body.starts_with(' ')))
}
