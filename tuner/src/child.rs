//! One measurement in a process of its own: how it is started, and what it does.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::plan::{Choice, Measured, Problem};
use crate::speeds::Speeds;

/// Says that this process is there for one measurement.
const VARIABLE: &str = "ANVILLM_TUNE_RUN";
const LOOK: Duration = Duration::from_millis(100);
/// Settings that take longer are of no use.
const TOO_LONG: Duration = Duration::from_secs(10 * 60);
/// The first one may have to build the code for the graphics card (`engine-strata/src/card_code.rs`). That is
/// only saved at its end, so ending it early would make every try begin from nothing.
const TOO_LONG_AT_FIRST: Duration = Duration::from_secs(30 * 60);

pub fn is_one() -> bool {
    std::env::var_os(VARIABLE).is_some()
}

/// `--simulated`: made-up speeds, to try the window without a model.
pub fn is_simulated() -> bool {
    std::env::args().any(|argument| argument == "--simulated")
}

/// Ends this process as soon as the one that started it is gone, however that happened.
pub fn end_with_parent() {
    std::thread::spawn(|| {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        std::process::exit(1);
    });
}

/// Measures and prints one line.
pub fn work() {
    end_with_parent();
    let speeds = if is_simulated() { crate::simulated::speeds() } else { real() };
    let line = match speeds {
        Ok(speeds) => speeds.to_json(),
        Err(problem) => serde_json::json!({ "problem": problem }),
    };
    println!("{line}");
}

#[cfg(feature = "strata")]
fn real() -> Result<Speeds, String> {
    crate::measure::speeds()
}

#[cfg(not(feature = "strata"))]
fn real() -> Result<Speeds, String> {
    Err("This Auto tune was built without the engine".to_owned())
}

/// The flags of this program go on to the child, and later ones win.
fn flags(choice: Choice) -> Vec<String> {
    let guessing = match choice.guesses {
        0 => ["--spec-type=none".to_owned(), String::new()],
        count => ["--spec-type=draft-mtp".to_owned(), format!("--spec-draft-n-max={count}")],
    };
    // In Eco the rests would be measured too, and the best threads are the same.
    let mut flags = vec![format!("--threads={}", choice.threads), "--power=standard".to_owned()];
    flags.extend(guessing.into_iter().filter(|flag| !flag.is_empty()));
    flags
}

pub fn measure(choice: Choice, first: bool, stop: &AtomicBool) -> Measured {
    let failed = |problem: String| Problem::Failed(problem);
    let program = std::env::current_exe().map_err(|error| failed(error.to_string()))?;
    let mut child = Command::new(program)
        .args(std::env::args_os().skip(1))
        .args(flags(choice))
        .env(VARIABLE, "1")
        // It ends when this end of the pipe closes.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| failed(error.to_string()))?;
    let ended = wait(&mut child, if first { TOO_LONG_AT_FIRST } else { TOO_LONG }, stop);
    if !matches!(ended, Ok(true)) {
        let _ = child.kill();
        // So that the graphics card is empty for whatever comes next.
        let _ = child.wait();
        return Err(ended.err().unwrap_or_else(|| failed("It took too long".to_owned())));
    }
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut text);
    }
    understand(&text).map_err(Problem::Failed)
}

/// `Ok(false)` when it took too long.
fn wait(child: &mut Child, too_long: Duration, stop: &AtomicBool) -> Result<bool, Problem> {
    let started = Instant::now();
    while started.elapsed() < too_long {
        if stop.load(Ordering::Relaxed) {
            return Err(Problem::Stopped);
        }
        match child.try_wait() {
            Ok(Some(_)) => return Ok(true),
            Ok(None) => std::thread::sleep(LOOK),
            Err(error) => return Err(Problem::Failed(error.to_string())),
        }
    }
    Ok(false)
}

/// The engine may print lines of its own before the result.
fn understand(text: &str) -> Result<Speeds, String> {
    let line = text.lines().rev().find_map(|line| serde_json::from_str::<serde_json::Value>(line).ok().filter(|line| line.is_object()));
    let line = line.ok_or("The model stopped without an error message")?;
    if let Some(problem) = line.get("problem").and_then(|problem| problem.as_str()) {
        return Err(problem.to_owned());
    }
    Speeds::from_json(&line).ok_or_else(|| "The model reported no speed".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_result_among_other_lines() {
        let speeds = Speeds { prefill: 300.5, decode: 41.25 };
        assert_eq!(understand(&format!("loading\n{}\nbye\n", speeds.to_json())), Ok(speeds));
        assert_eq!(understand(r#"{"problem":"no card"}"#), Err("no card".to_owned()));
        assert!(understand("").is_err() && understand(r#"{"prefill":0,"decode":1}"#).is_err());
    }

    #[test]
    fn flags_are_understood_by_the_settings() {
        for (guesses, count) in [(0, 3), (2, 4)] {
            assert_eq!(flags(Choice { threads: 8, guesses }).len(), count);
        }
    }
}
