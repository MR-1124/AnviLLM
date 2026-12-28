//! `get_file_outline`: the lines of a file that begin something, such as a function or a
//! heading. It looks at single lines only, which is right for nearly all code and never slow.

use std::path::Path;

use super::look::{shorten, MOST_LETTERS};
use super::{place, text};
use crate::tools::Call;

const MOST_ENTRIES: usize = 250;
const LONGEST_LINE: usize = 140;

/// Words that may stand in front of a definition.
const BEFORE: [&str; 16] = [
    "pub", "pub(crate)", "pub(super)", "const", "unsafe", "async", "export", "default", "public",
    "private", "protected", "internal", "static", "abstract", "final", "override",
];
/// Words that begin a definition, in Rust, JavaScript, TypeScript, Python, C, C#, Java and Go.
const BEGIN: [&str; 19] = [
    "fn", "struct", "enum", "trait", "impl", "mod", "type", "union", "macro_rules!", "function",
    "function*", "class", "interface", "namespace", "def", "func", "#define", "typedef", "record",
];

pub fn outline(call: &Call, folder: &Path) -> Result<String, String> {
    let place = place::existing(folder, call.get("path").unwrap_or_default())?;
    let file = text::load(&place.path, &place.name)?;
    let ending = place.name.rsplit('.').next().unwrap_or_default().to_lowercase();
    let begins: fn(&str) -> bool = match ending.as_str() {
        "md" | "markdown" => |line| line.starts_with('#'),
        "html" | "htm" => tag,
        "json" | "txt" | "csv" => {
            return Err(format!("{} has no functions or types. Use read_file.", place.name));
        }
        _ => definition,
    };
    let total = file.text.lines().count();
    let mut result = format!("{} lines\n", total);
    let mut found = 0;
    let mut in_code = false;
    for (at, line) in file.text.lines().enumerate() {
        in_code ^= ending == "md" && line.trim_start().starts_with("```");
        if in_code || !begins(line.trim_end()) {
            continue;
        }
        found += 1;
        if found > MOST_ENTRIES || result.len() > MOST_LETTERS {
            result.push_str("[More follows. Use search_file or read_file with offset.]");
            break;
        }
        let line = line.trim_end().trim_end_matches('{').trim_end();
        result.push_str(&format!("{:>4}  {}\n", at + 1, shorten(line, LONGEST_LINE)));
    }
    if found == 0 {
        return Err(format!("Nothing found in {} ({total} lines). Use read_file.", place.name));
    }
    Ok(result.trim_end().to_owned())
}

fn definition(line: &str) -> bool {
    let mut words = line.split_whitespace().skip_while(|word| BEFORE.contains(word));
    let first = words.next().unwrap_or_default();
    // `impl<T> Name<T>` and `extern "C" fn name` too.
    if BEGIN.contains(&first.split('<').next().unwrap_or_default()) || first == "extern" {
        return true;
    }
    let indented = line.starts_with([' ', '\t']);
    let assigned = |text: &str| text.contains("=>") || text.contains("= function");
    match first {
        "let" | "var" => !indented && assigned(line),
        // `const name = () => {` in JavaScript, and constants of a whole file.
        _ if line.trim_start().starts_with("const ") || line.trim_start().starts_with("export const ") => {
            !indented || assigned(line)
        }
        // `int main(void) {` in C.
        _ => !indented && line.ends_with('{') && line.contains('(') && !line.starts_with(['@', '#', '}']),
    }
}

fn tag(line: &str) -> bool {
    let line = line.trim_start();
    let begins = ["<script", "<style", "<body", "<head", "<main", "<section", "<h1", "<h2", "<canvas"];
    line.contains(" id=") || begins.iter().any(|tag| line.starts_with(tag)) || {
        // Functions inside a script.
        line.starts_with("function ") || line.starts_with("class ") || line.starts_with("async function ")
    }
}
