//! The result as text for the clipboard, so that people can compare their computers. It holds
//! parts, settings and speeds. No names of the user, the computer, folders or files go in here.

use crate::computer::Computer;
use crate::plan::{Choice, Outcome};

pub fn text(computer: &Computer, now: Choice, outcome: &Outcome, simulated: bool) -> String {
    let unknown = || "unknown".to_owned();
    let processor = computer.processor.clone().unwrap_or_else(unknown);
    let threads = computer.threads.map(|count| format!(", {count} threads")).unwrap_or_default();
    let better = outcome.choice != now;
    let line = |name: &str, new: String, old: String| match better {
        true => format!("{name}: {new} (before: {old})"),
        false => format!("{name}: {new}"),
    };
    let speed = |speed: f64| format!("{speed:.1} tok/s");
    [
        format!("AnviLLM Auto tune (beta){}", if simulated { ", made-up speeds" } else { "" }),
        format!("Graphics card: {}", computer.card_with_size().unwrap_or_else(unknown)),
        format!("Processor: {processor}{threads}"),
        format!("RAM: {}", computer.ram_gb.map_or_else(unknown, |size| format!("{size} GB"))),
        line("Settings", settings(outcome.choice), settings(now)),
        line("Decode", speed(outcome.after.decode), speed(outcome.before.decode)),
        line("Prefill", speed(outcome.after.prefill), speed(outcome.before.prefill)),
    ]
    .join("\n")
}

fn settings(choice: Choice) -> String {
    format!("{} processor threads, {} guessed ahead", choice.threads, match choice.guesses {
        0 => "no tokens".to_owned(),
        1 => "1 token".to_owned(),
        count => format!("{count} tokens"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speeds::Speeds;

    const NOW: Choice = Choice { threads: 6, guesses: 1 };
    const BEFORE: Speeds = Speeds { prefill: 354.94, decode: 40.2 };

    fn computer() -> Computer {
        Computer {
            card: Some("NVIDIA GeForce GTX 1660 Ti".into()),
            card_gb: Some(6),
            card_level: Some((7, 5)),
            processor: Some("AMD Ryzen 5 4600H".into()),
            threads: Some(12),
            ram_gb: Some(16),
        }
    }

    #[test]
    fn holds_the_parts_and_the_speeds_and_nothing_else() {
        let outcome = Outcome { choice: NOW, before: BEFORE, after: BEFORE };
        assert_eq!(
            text(&computer(), NOW, &outcome, false),
            "AnviLLM Auto tune (beta)\nGraphics card: NVIDIA GeForce GTX 1660 Ti, 6 GB\n\
             Processor: AMD Ryzen 5 4600H, 12 threads\nRAM: 16 GB\n\
             Settings: 6 processor threads, 1 token guessed ahead\nDecode: 40.2 tok/s\nPrefill: 354.9 tok/s"
        );
    }

    #[test]
    fn says_what_it_was_before_and_what_is_unknown() {
        let choice = Choice { threads: 12, guesses: 0 };
        let outcome = Outcome { choice, before: BEFORE, after: Speeds { prefill: 360.0, decode: 45.0 } };
        let text = text(&Computer::default(), NOW, &outcome, false);
        assert!(text.contains("Decode: 45.0 tok/s (before: 40.2 tok/s)"));
        assert!(text.contains("12 processor threads, no tokens guessed ahead (before: 6 processor threads, 1 token guessed ahead)"));
        assert!(text.contains("Graphics card: unknown\nProcessor: unknown\nRAM: unknown"));
    }
}
