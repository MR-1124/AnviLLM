//! What the user wrote, as Markdown. The window shows it letter by letter, so the file should too:
//! lines stay lines, and a "# " or a "<tag>" is not taken for a heading or for HTML. Blocks of code
//! are left alone.

use crate::fence::Fence;

pub fn as_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut open: Option<Fence> = None;
    let mut lines = text.trim_end().lines().peekable();
    while let Some(line) = lines.next() {
        match &open {
            Some(fence) => {
                out.push_str(line);
                if fence.closes(line) {
                    open = None;
                }
            }
            None => {
                open = Fence::opens(line).map(|(fence, _)| fence);
                if Fence::indented(line) {
                    out.push_str(line);
                } else {
                    match open {
                        Some(_) => out.push_str(line),
                        None => out.push_str(&plain(line)),
                    }
                    // Two spaces keep the next line on a line of its own.
                    let goes_on = lines.peek().is_some_and(|next| !next.trim().is_empty() && Fence::opens(next).is_none());
                    if open.is_none() && goes_on && !line.trim().is_empty() {
                        out.push_str("  ");
                    }
                }
            }
        }
        out.push('\n');
    }
    out.truncate(out.trim_end_matches('\n').len());
    out
}

/// One line that is not code.
pub fn plain(line: &str) -> String {
    let start = line.trim_start();
    let mut out = line[..line.len() - start.len()].to_owned();
    let chars: Vec<char> = start.chars().collect();
    let underline = |sign: char| !start.trim().is_empty() && start.trim().chars().all(|letter| letter == sign);
    let digits = chars.iter().take_while(|letter| letter.is_ascii_digit()).count();
    let ordered = digits > 0 && matches!(chars.get(digits), Some('.' | ')')) && gap(&chars, digits + 1);
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '`' {
            let mut run = at + 1;
            while chars.get(run) == Some(&'`') {
                run += 1;
            }
            if let Some(close) = closing_run(&chars, run, run - at) {
                out.extend(chars[at..close].iter().copied());
                at = close;
                continue;
            }
            // One backtick that closes nothing is only a letter, so it must not begin a code span later.
            for _ in at..run {
                out.push_str("\\`");
            }
            at = run;
            continue;
        }
        let letter = chars[at];
        let marker = (at == 0
            && (start.starts_with('#')
                || start.starts_with('>')
                || underline('-')
                || underline('=')
                || (matches!(letter, '-' | '+') && gap(&chars, 1))))
            || (ordered && at == digits);
        let escape = marker
            || matches!(letter, '\\' | '*' | '_')
            || (letter == '<' && chars.get(at + 1).is_some_and(|next| next.is_ascii_alphabetic() || "/!?".contains(*next)))
            || (letter == '&' && entity(&chars, at));
        if escape {
            out.push('\\');
        }
        out.push(letter);
        at += 1;
    }
    out
}

fn gap(chars: &[char], at: usize) -> bool {
    chars.get(at).is_none_or(|letter| *letter == ' ' || *letter == '\t')
}

/// The end of the next run of exactly `length` backticks.
fn closing_run(chars: &[char], from: usize, length: usize) -> Option<usize> {
    let mut at = from;
    while at < chars.len() {
        if chars[at] == '`' {
            let mut end = at + 1;
            while chars.get(end) == Some(&'`') {
                end += 1;
            }
            if end - at == length {
                return Some(end);
            }
            at = end;
        } else {
            at += 1;
        }
    }
    None
}

/// Whether `&` at `at` begins a character or numeric entity, such as `&lt;` or `&#38;`.
fn entity(chars: &[char], at: usize) -> bool {
    let mut end = at + 1;
    if chars.get(end) == Some(&'#') {
        end += 1;
        if chars.get(end).is_some_and(|letter| matches!(letter, 'x' | 'X')) {
            end += 1;
        }
    }
    let start = end;
    while chars.get(end).is_some_and(|letter| letter.is_ascii_alphanumeric()) {
        end += 1;
    }
    end > start && chars.get(end) == Some(&';')
}
