//! The start text as the model has read it, kept for the next start of the program.

use std::path::Path;

use anyhow::Result;

use crate::runner::Runner;

/// Reads the start text and saves it. `stopped` ends it between two chunks. `true` when it is saved;
/// without that (a full drive) the text is only read again next time.
///
/// The caller restores this file before a prompt that cannot continue the state in the model
/// (`starts.rs`), so no other copy of the start state is kept.
pub fn read_and_save(runner: &mut dyn Runner, start: &[u32], next: u32, file: Option<&Path>, stopped: &dyn Fn() -> bool) -> Result<bool> {
    let _awake = crate::power::awake();
    // Something has to come after the part that is kept.
    let mut tokens = start.to_vec();
    tokens.push(next);
    runner.read_start(&tokens, start.len(), &mut |_| {
        anyhow::ensure!(!stopped(), "stopped");
        Ok(())
    })?;
    Ok(file.is_some_and(|file| runner.save(file).is_ok()))
}

/// `false`: there is none that fits, so the text has to be read. The caller has compared the key.
pub fn restore(runner: &mut dyn Runner, start: &[u32], file: &Path) -> bool {
    runner.restore(start, file)
}
