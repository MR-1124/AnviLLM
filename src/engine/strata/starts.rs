//! The start texts of the thinking settings, and the way back to one for a new chat.
//!
//! Every setting has another start text. Each one is read once and then lies in a file of its own,
//! because a copy in RAM would cost 64 MiB.

use anvillm_engine_strata::{self as strata, Config, Loaded, Prompt, ThinkEffort};
use anyhow::Result;

use super::start;
use crate::engine::SYSTEM;

struct Start {
    effort: ThinkEffort,
    /// The tools it lists. The user can turn one off, and then the file of this setting is written anew.
    tools: String,
    tokens: Vec<u32>,
    /// Its file was written or checked by this run of the program.
    on_disk: bool,
}

#[derive(Default)]
pub struct Starts(Vec<Start>);

impl Starts {
    fn of(&mut self, loaded: &Loaded<'_, '_>, config: &Config) -> Result<&mut Start> {
        self.0.retain(|start| start.effort != config.effort || start.tools == config.tools_json);
        let at = match self.0.iter().position(|start| start.effort == config.effort) {
            Some(at) => at,
            None => {
                let text = strata::start_text(loaded.family, SYSTEM, &config.tools_json, config.effort)?;
                let tokens = loaded.tokenizer.encode(&text)?;
                self.0.push(Start { effort: config.effort, tools: config.tools_json.clone(), tokens, on_disk: false });
                self.0.len() - 1
            }
        };
        Ok(&mut self.0[at])
    }

    pub fn tokens(&mut self, loaded: &Loaded<'_, '_>, config: &Config) -> Result<Vec<u32>> {
        Ok(self.of(loaded, config)?.tokens.clone())
    }

    /// Afterwards the model knows the start text of this setting, and nothing else.
    pub fn go_to(&mut self, loaded: &mut Loaded<'_, '_>, config: &Config, stopped: &dyn Fn() -> bool) -> Result<()> {
        // Without `STRATA_PICTURE_GUESS` a chat with pictures puts the guessing head aside, and the saved text has it.
        loaded.gpu.text_again()?;
        let start = self.of(loaded, config)?;
        let file = start::file(config.effort);
        if let Some(file) = file.as_deref().filter(|_| start.on_disk) {
            if strata::restore(loaded.gpu, &start.tokens, file) {
                if std::env::var_os("ANVILLM_DEBUG_TIMING").is_some() {
                    eprintln!("[start] back to the start text");
                }
                return Ok(());
            }
        }
        start.on_disk = start::get_ready(loaded, config, &start.tokens, file.as_deref(), stopped)?;
        Ok(())
    }

    /// For a prompt that can't go on from what the model knows: a new chat, another setting, or
    /// an earlier message that was changed.
    pub fn go_back_for(
        &mut self,
        loaded: &mut Loaded<'_, '_>,
        config: &Config,
        prompt: &Prompt,
        stopped: &dyn Fn() -> bool,
    ) -> Result<()> {
        // A prompt with pictures finds its own way back in `prefill_image_cached_with`.
        if prompt.shown.is_some() {
            return Ok(());
        }
        loaded.gpu.text_again()?;
        if loaded.gpu.prefix_reuses(&prompt.tokens, prompt.history) {
            return Ok(());
        }
        self.go_to(loaded, config, stopped)
    }
}
