//! The window: what it says before, while and after the measurements run on a thread of their own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use slint::{ComponentHandle, SharedString};

use crate::computer::Computer;
use crate::from_strata::cores::physical_cores;
use crate::options::Options;
use crate::plan::{self, Choice, Free, Outcome, Problem};
use crate::{child, palette, power, saved, setup, share, top_bar, Page, Setup, Theme, TuneWindow};

/// Set by AnviLLM, which has let go of its model then.
const FROM_ANVILLM: &str = "ANVILLM_TUNE_FROM_WINDOW";

/// Below the first test. Which cards are prepared already: `engine-strata/src/card_code.rs`.
const FIRST: &str = "This one can take 5 minutes longer if AnviLLM has never run a model on this computer";

pub fn run() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
    let from_window = std::env::var_os(FROM_ANVILLM).is_some();
    if from_window {
        child::end_with_parent();
    }
    let ui = TuneWindow::new()?;
    ui.global::<Theme>().set_colors(palette::COLORS);
    ui.set_alone(!from_window);
    ui.set_tuned(saved::is_tuned());
    let stop = Arc::new(AtomicBool::new(false));

    let (weak, flag) = (ui.as_weak(), stop.clone());
    ui.on_start(move || start(&weak.unwrap(), &flag));
    let flag = stop.clone();
    ui.on_stop(move || flag.store(true, Ordering::Relaxed));
    let weak = ui.as_weak();
    ui.on_put_back(move || {
        let ui = weak.unwrap();
        match saved::put_back() {
            Ok(()) => {
                ui.set_tuned(false);
                ui.set_page(Page::Before);
                ui.set_note("The default settings have been restored.".into());
            }
            Err(problem) => ui.set_note(problem.into()),
        }
    });
    ui.on_leave(|| {
        let _ = slint::quit_event_loop();
    });
    top_bar::connect(&ui);
    setup::connect(&ui, &stop);
    ui.set_has_model(setup::has_model());
    if !ui.get_has_model() {
        ui.global::<Setup>().invoke_open();
    }
    ui.run()
    // Leaving ends a measurement too, because its pipe closes.
}

fn start(ui: &TuneWindow, stop: &Arc<AtomicBool>) {
    ui.set_note(SharedString::new());
    if power::on_battery() {
        return ui.set_note("The computer is running on battery power. Plug in the charger, then start.".into());
    }
    let (now, free) = match now() {
        Ok(found) => found,
        Err(problem) => return ui.set_note(problem.into()),
    };
    if !free.threads && !free.guesses {
        let text = "You have set the CPU threads and speculative decoding yourself, so there is nothing left to tune.";
        return ui.set_note(text.into());
    }
    stop.store(false, Ordering::Relaxed);
    ui.set_part(0.0);
    ui.set_step("Getting ready".into());
    ui.set_left(SharedString::new());
    ui.set_page(Page::Running);
    let (weak, stop) = (ui.as_weak(), stop.clone());
    std::thread::spawn(move || {
        let result = tune(&weak, &stop, now, free).map(|outcome| {
            let shared = share::text(&Computer::this(), now, &outcome, child::is_simulated());
            (outcome, shared)
        });
        let _ = weak.upgrade_in_event_loop(move |ui| finish(&ui, now, result));
    });
}

/// The settings in use, and which of them may change.
fn now() -> Result<(Choice, Free), String> {
    let options = Options::read()?;
    let free = saved::free(&options);
    #[cfg(feature = "strata")]
    if !child::is_simulated() {
        let config = crate::settings::Settings::beside_program()?.config();
        return Ok((Choice { threads: config.threads, guesses: config.drafts }, free));
    }
    let guesses = options.whole("spec-draft-n-max").unwrap_or(1) as usize;
    let guesses = if options.text("spec-type") == Some("none") { 0 } else { guesses };
    Ok((Choice { threads: options.whole("threads").unwrap_or(6) as usize, guesses }, free))
}

fn tune(weak: &slint::Weak<TuneWindow>, stop: &AtomicBool, now: Choice, free: Free) -> Result<Outcome, Problem> {
    let logical = std::thread::available_parallelism().map_or(now.threads, usize::from);
    let counts = plan::thread_counts(physical_cores(), logical);
    let all = plan::length(now, free, &counts);
    let started = Instant::now();
    let mut done = 0;
    let outcome = plan::search(now, free, &counts, &mut |choice, about| {
        let step = format!("Test {} of at most {all}: {about}", done + 1);
        let left = match done {
            0 => FIRST.to_owned(),
            _ => left(started.elapsed().as_secs_f64() / done as f64 * (all - done) as f64),
        };
        let part = done as f32 / all as f32;
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_step(step.into());
            ui.set_left(left.into());
            ui.set_part(part);
        });
        done += 1;
        child::measure(choice, done == 1, stop)
    })?;
    if outcome.choice != now {
        saved::keep(now, outcome.choice).map_err(Problem::Failed)?;
    }
    Ok(outcome)
}

fn left(seconds: f64) -> String {
    match (seconds / 60.0).ceil() as u32 {
        0 | 1 => "About a minute left".to_owned(),
        minutes => format!("At most about {minutes} minutes left"),
    }
}

fn finish(ui: &TuneWindow, now: Choice, result: Result<(Outcome, String), Problem>) {
    ui.set_tuned(saved::is_tuned());
    match result {
        Ok((outcome, shared)) => {
            ui.set_result(shared.into());
            let speed = |speed: f64| SharedString::from(format!("{speed:.1}"));
            ui.set_better(outcome.choice != now);
            ui.set_changes(changes(now, outcome.choice).into());
            ui.set_decode_before(speed(outcome.before.decode));
            ui.set_decode_after(speed(outcome.after.decode));
            ui.set_prefill_before(speed(outcome.before.prefill));
            ui.set_prefill_after(speed(outcome.after.prefill));
            ui.set_page(Page::Done);
        }
        Err(problem) => {
            ui.set_note(match problem {
                Problem::Stopped => "Stopped. Nothing was changed.".into(),
                Problem::Failed(problem) => format!("Auto tune failed: {problem}").into(),
            });
            ui.set_page(Page::Before);
        }
    }
}

fn changes(old: Choice, new: Choice) -> String {
    let mut changes = Vec::new();
    if old.threads != new.threads {
        changes.push(format!("CPU threads: {} instead of {}", new.threads, old.threads));
    }
    if old.guesses != new.guesses {
        changes.push(format!("Draft tokens: {} instead of {}", new.guesses, old.guesses));
    }
    changes.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_changed() {
        let old = Choice { threads: 6, guesses: 1 };
        assert_eq!(changes(old, old), "");
        assert_eq!(changes(old, Choice { threads: 12, ..old }), "CPU threads: 12 instead of 6");
        assert_eq!((left(20.0), left(190.0)), ("About a minute left".into(), "At most about 4 minutes left".into()));
    }
}
