//! Keeps the paths in a compiler's arguments inside the project folder.
//!
//! An argument can hold a path anywhere: behind an option, with or without a sign between them. First
//! the words are looked at, then links on the disk are followed, because one inside the folder can
//! lead anywhere.

use std::path::Path;

use super::place::plain;

/// Options of one letter with a name or path right behind them.
const LETTERS: &str = "ILDUolFT";
const LETTERS_OF_CL: &str = "IDU";
/// Options of several letters with a path right behind them.
const NAMES: [&str; 20] = [
    "-MF", "-MT", "-MQ", "-MJ", "-MMD", "-MD", "-include", "-include-pch", "-imacros", "-isystem",
    "-isystem-after", "-iquote", "-idirafter", "-isysroot", "-iprefix", "-iframework", "-ivfsoverlay",
    "--sysroot", "-dumpdir", "-working-directory",
];
/// The same for Microsoft's compiler, which takes `-` for `/` as well.
const NAMES_OF_CL: [&str; 16] = [
    "Fo", "Fe", "Fd", "Fa", "Fm", "Fp", "FR", "Fr", "Fi", "FI", "FU", "AI", "doc", "external:I",
    "Tc", "Tp",
];
/// What follows these in a cargo command is the name of something, not a path.
const NAMED: [&str; 10] =
    ["-p", "--package", "--exclude", "--bin", "--example", "--test", "--bench", "-F", "--features", "--profile"];

/// Why the words of an argument are refused.
pub fn problem(program: &str, argument: &str) -> Option<&'static str> {
    if paths(program, argument).into_iter().any(|text| is_unsafe(text) && !(text == argument && is_option_of_cl(program, text))) {
        return Some("only paths inside the project folder work");
    }
    let hidden = program != "cargo" && argument.split(',').any(|piece| hides_path(program, piece));
    hidden.then_some("write the path as an argument of its own, after the option")
}

/// The argument, and what is left of it from every place where a path can begin.
fn paths<'a>(program: &str, argument: &'a str) -> Vec<&'a str> {
    let mut found = vec![argument];
    for piece in argument.split(',') {
        found.extend(piece.split(['=', ';']));
        // `/Fe:C:\x` and `-Fe:/x`
        found.extend(piece.split_once(':').filter(|(name, _)| name.len() > 1).map(|(_, value)| value));
        if program == "cl" {
            let option = piece.strip_prefix(['/', '-']).unwrap_or_default();
            found.extend(option.strip_prefix(|letter| LETTERS_OF_CL.contains(letter)));
            found.extend(NAMES_OF_CL.iter().filter_map(|name| option.strip_prefix(name)));
            continue;
        }
        if piece.starts_with('-') && !piece.starts_with("--") {
            found.extend(piece.get(2..));
        }
        found.extend(NAMES.iter().filter_map(|name| piece.strip_prefix(name)));
    }
    found
}

/// Microsoft's compiler writes its options as `/O2` or `/Fe:name`.
fn is_option_of_cl(program: &str, text: &str) -> bool {
    program == "cl"
        && text.starts_with('/')
        && !text[1..].contains(['/', '\\'])
        && !text.contains("..")
        && (!text.contains('.') || text.contains(':'))
}

fn is_unsafe(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.contains("..")
        || text.starts_with(['/', '\\', '~'])
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || bytes.windows(3).any(|part| {
            part[0].is_ascii_alphabetic() && part[1] == b':' && (part[2] == b'/' || part[2] == b'\\')
        })
}

/// An option that is not known here with a path right behind it. Where the path begins is anyone's
/// guess, and it could begin with the slash.
fn hides_path(program: &str, piece: &str) -> bool {
    let head = piece.split('=').next().unwrap_or_default();
    if !head.starts_with('-') || !head.contains(['/', '\\']) {
        return false;
    }
    let follows = |rest: Option<&str>| rest.is_some_and(|rest| !rest.starts_with('-'));
    let known = match program {
        "cl" => {
            head[1..].starts_with(|letter| LETTERS_OF_CL.contains(letter))
                || NAMES_OF_CL.iter().any(|name| follows(head[1..].strip_prefix(name)))
        }
        _ => {
            head[1..].starts_with(|letter| LETTERS.contains(letter))
                || NAMES.iter().any(|name| follows(head.strip_prefix(name)))
        }
    };
    !known
}

/// The first argument that leads out of `root` through a link. The words were checked before.
/// `cwd` is where the program will run.
pub fn led_out<'a>(program: &str, arguments: &'a [String], cwd: &Path, root: &Path) -> Option<&'a str> {
    let cwd = plain(cwd);
    let mut command = program == "cargo";
    let mut before = "";
    arguments.iter().map(String::as_str).find(|argument| {
        let name = program == "cargo" && NAMED.contains(&before);
        // `cargo test` is not about a folder called test.
        let skipped = name || (command && !argument.starts_with(['-', '+']) && before != "--color");
        command &= !skipped;
        before = argument;
        !skipped && paths(program, argument).into_iter().any(|path| leads_out(path, &cwd, root))
    })
}

fn leads_out(path: &str, cwd: &Path, root: &Path) -> bool {
    // What still begins with a slash is an option, and Windows has an empty file of this name everywhere.
    if path.starts_with('/') || path.eq_ignore_ascii_case("nul") {
        return false;
    }
    let path = cwd.join(path.replace('\\', "/"));
    // What isn't there yet is made where the last folder that is there really is. A link that leads
    // nowhere counts as something, so nothing is written through it.
    let there = path.ancestors().find(|path| path.symlink_metadata().is_ok());
    !there.is_some_and(|there| there.canonicalize().is_ok_and(|real| real.starts_with(root)))
}
