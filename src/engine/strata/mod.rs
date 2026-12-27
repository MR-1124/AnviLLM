//! RustingStrata behind the connection: a model in this process, on the graphics card.

mod ahead;
mod answer;
mod checksum;
mod experts;
mod fit;
mod loading;
mod old_pictures;
mod settings;
mod start;
mod starts;
mod turns;
#[cfg(test)]
mod real_model;
#[cfg(test)]
mod real_pictures;
#[cfg(test)]
mod real_long_edits;
#[cfg(test)]
mod real_long_job;
#[cfg(test)]
mod real_tools;
#[cfg(test)]
mod real_speed;
#[cfg(test)]
mod real_waits;
#[cfg(test)]
mod real_react;
#[cfg(test)]
mod real_read_ahead;
#[cfg(test)]
mod real_same;
#[cfg(test)]
mod real_stop_time;
#[cfg(test)]
mod real_continues;
#[cfg(test)]
mod real_start;
#[cfg(test)]
mod real_think;
#[cfg(test)]
mod real_unload;
#[cfg(test)]
mod real_spaces;
#[cfg(test)]
mod real_repeat;

use anvillm_engine_strata::{was_stopped, with_model_watched, Pictures, ThinkEffort};

use self::answer::Chat;
use self::settings::Settings;
use super::{tools_json, Info, Link, Model, Usage};
use crate::effort::{Effort, Offered};
use crate::options::Options;

pub struct Strata {
    settings: Result<Settings, String>,
}

impl Strata {
    /// The model that is named in the user's settings.
    pub fn beside_program() -> Self {
        Self { settings: Settings::beside_program() }
    }
}

impl Model for Strata {
    fn name(&self) -> String {
        match &self.settings {
            Ok(settings) => settings.name(),
            Err(_) => "The model".to_owned(),
        }
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        let mut config = self.settings?.config();
        config.tools_json = tools_json();
        let loading = link.loading();
        if !loading(0.0) {
            return Ok(());
        }
        let watch = loading::watch(&link);
        let mut pictures = Pictures::new(&config, link.looking());
        let first = config.clone();
        let worked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_model_watched(&first, watch, move |loaded| {
                let board = link.experts();
                experts::describe(&board, loaded.shape);
                let family = loaded.family;
                let efforts = Offered::those(|one| family.efforts().contains(&effort(one)));
                let efforts = if loaded.thinks_unasked { efforts } else { efforts.usually(Effort::Off) };
                config.effort = effort(efforts.nearest(Effort::default()));
                pictures.for_model(loaded.width);
                let pictures_too = pictures.can_see() && family.picture_marks().is_some();
                let info = Info { context_tokens: config.context, pictures: pictures_too, efforts };
                let mut chat = Chat::new(loaded, pictures, board);
                if !loading(0.9) {
                    return Ok(());
                }
                chat.get_ready(&config, &|| !loading(0.9))?;
                if !loading(1.0) {
                    return Ok(());
                }
                link.reading_ahead().serve(info, |job| {
                    config.effort = effort(job.request.effort);
                    // The user can turn a tool on or off at any time.
                    config.tools_json = tools_json();
                    // With a mistake in the file, the last good values stay.
                    // They are another model's when one was chosen that is not loaded yet.
                    if let Some(options) = Options::read().ok().filter(|options| settings::are_for(options, &config)) {
                        settings::for_answers(&options, &mut config);
                    }
                    match job.ahead {
                        true => chat.read_ahead(&config, job).map(|()| Usage::default()),
                        false => chat.answer(&config, job),
                    }
                    .map_err(answer_problem)
                });
                Ok(())
            })
            .or_else(|problem| if was_stopped(&problem) { Ok(()) } else { Err(start_problem(problem, &first)) })
        }));
        match worked {
            Ok(result) => result,
            // A caught panic: nothing on the card can be trusted any more, so the model is let go.
            Err(_) => Err("The engine hit an internal problem. Please load the model again.".to_owned()),
        }
    }
}

fn effort(effort: Effort) -> ThinkEffort {
    match effort {
        Effort::XHigh => ThinkEffort::XHigh,
        Effort::Usual | Effort::High => ThinkEffort::High,
        Effort::Low => ThinkEffort::Low,
        Effort::Off => ThinkEffort::Off,
    }
}

/// The problem with all its causes, on one line because the window shows it in one.
fn explain(problem: impl std::fmt::Display) -> String {
    format!("{problem:#}").replace('\n', " ")
}

/// One plain sentence when the graphics card ran out of room during an answer.
fn answer_problem(problem: anyhow::Error) -> String {
    if anvillm_engine_strata::is_full(&problem) {
        "the graphics card ran out of room; load the model again".to_owned()
    } else {
        explain(problem)
    }
}

/// One plain sentence when the graphics card ran out of room while loading, or can't be used at all.
fn start_problem(problem: anyhow::Error, config: &anvillm_engine_strata::Config) -> String {
    if anvillm_engine_strata::is_full(&problem) {
        "The graphics card ran out of room. Close other programs that use it, then load the model again."
            .to_owned()
    } else {
        anvillm_engine_strata::card_problem(&problem, config).unwrap_or_else(|| explain(problem))
    }
}
