//! What the window costs, so that a new version that costs more is noticed. It opens windows for two
//! minutes, so it only runs when asked:
//! `cargo test --release --test cost -- --ignored --nocapture`

use std::process::Command;

/// States of `src/measure.rs`, and the most times that the window may be drawn in 20 seconds. That
/// number is the same on every computer. The processor time is not, so it is printed for the table
/// in README.md.
const STATES: [(&str, u32); 4] = [("idle", 60), ("thinking", 240), ("replying", 420), ("long-chat", 60)];

#[test]
#[ignore = "opens windows for two minutes"]
fn the_window_is_not_drawn_more_often_than_needed() {
    let mut too_often = Vec::new();
    for (state, most) in STATES {
        let report = std::env::temp_dir().join(format!("anvillm-cost-{state}.txt"));
        let _ = std::fs::remove_file(&report);
        let window = Command::new(env!("CARGO_BIN_EXE_anvillm-gui"))
            .args(["--state", state, "--report"])
            .arg(&report)
            .status();
        assert!(window.unwrap().success());
        let line = std::fs::read_to_string(&report).unwrap();
        println!("{}", line.trim());
        if repaints(&line).unwrap() > most {
            too_often.push(format!("{state}: at most {most}, {}", line.trim()));
        }
    }
    assert!(too_often.is_empty(), "Find out what draws the window: {too_often:#?}");
}

/// The number before the word "repaints".
fn repaints(line: &str) -> Option<u32> {
    line.split(" repaints").next()?.rsplit(' ').next()?.parse().ok()
}
