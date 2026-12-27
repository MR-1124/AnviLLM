//! Measures the speed with the real model and the settings of now, flags included. Everything
//! that touches the engine is in this file.

use std::time::Duration;

use anvillm_engine_strata::{self as strata, Config, Loaded, Pictures, Role, Scribe, ThinkEffort, Turn, Writer};

use crate::settings::Settings;
use crate::speeds::Speeds;
use crate::texts;

/// Tokens of one answer that counts.
const ANSWER: usize = 220;
const WARM_UP: usize = 80;

#[derive(Default)]
struct Took {
    read: (usize, Duration),
    written: (usize, Duration),
}

pub fn speeds() -> Result<Speeds, String> {
    let mut config = Settings::beside_program()?.config();
    config.effort = ThinkEffort::Off;
    config.tools_json = String::new();
    strata::with_model(&config, |mut loaded| {
        let scribe = Scribe::new(loaded.family, loaded.tokenizer);
        let mut ask = |text: &str, most: usize| ask(&mut loaded, &config, &scribe, text, most);
        ask(texts::WARM_UP, WARM_UP)?;
        let long = ask(&texts::long(), ANSWER)?;
        let answers = [ask(texts::STORY, ANSWER)?, ask(texts::CODE, ANSWER)?];
        let written = answers.iter().chain([&long]).fold((0, Duration::ZERO), |sum, took| {
            (sum.0 + took.written.0, sum.1 + took.written.1)
        });
        let speed = |(tokens, time): (usize, Duration)| tokens as f64 / time.as_secs_f64().max(0.001);
        let speeds = Speeds { prefill: speed(long.read), decode: speed(written) };
        println!("{}", speeds.to_json());
        // Leaving here skips the engine's notes about the experts that were used most. They should
        // come from the user's chats, and every measurement should begin with the same ones.
        std::process::exit(0)
    })
    .map_err(|problem| format!("{problem:#}").replace('\n', " "))
}

/// One question in a chat of its own.
fn ask(loaded: &mut Loaded<'_, '_>, config: &Config, scribe: &Scribe<'_>, text: &str, most: usize) -> anyhow::Result<Took> {
    let Loaded { gpu, tokenizer, family, .. } = loaded;
    let family = *family;
    let start = tokenizer.encode(&strata::start_text(family, "You are a helpful assistant.", "", config.effort)?)?;
    let pictures = Pictures::new(config, |_| {});
    let prompt = scribe.build(&start, &[Turn::new(Role::User, text)], false, &pictures)?;
    let read = strata::read(gpu, &prompt, &|| false, &|_, _| {})?.expect("nobody stops it");
    let mut sampler = strata::sampler(config, family, tokenizer);
    let mut watch = |_: &mut strata::GpuModel<'_>, _| {};
    let writer = &mut Writer { gpu, family, tokenizer, sampler: &mut sampler, watch: &mut watch };
    let written = writer.write(&read.logits, most, false, &|| false, &mut |_| {})?;
    Ok(Took { read: (read.new, read.time), written: (written.tokens.len(), written.time) })
}
