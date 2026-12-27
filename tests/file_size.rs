//! Every feature has its own file. A file that passes this limit does more than one job.

use std::fs;
use std::path::Path;

const MOST_LINES: usize = 300;

/// Files that do one job and would only get worse by splitting: path, most lines, and the reason.
/// Splitting comes first. None needs it now.
const EXCEPTIONS: [(&str, usize, &str); 0] = [];

#[test]
fn no_source_file_grows_too_big() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut folders: Vec<_> = ["src", "engine-strata/src", "tuner/src", "tuner/ui", "ui", "tools", "tests"].map(|name| root.join(name)).into();
    let mut too_big = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.ends_with("Cargo.lock") {
                // Written by cargo, one entry for each library.
            } else if let Ok(text) = fs::read_to_string(&path) {
                let lines = text.lines().count();
                let exception = EXCEPTIONS.iter().find(|(name, _, _)| path == root.join(name));
                if lines > exception.map_or(MOST_LINES, |(_, most, _)| *most) {
                    too_big.push(format!("{}: {lines} lines", path.display()));
                }
            }
        }
    }
    assert!(too_big.is_empty(), "Split these files: {too_big:#?}");
}
