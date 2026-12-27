//! Gets the model ready for the first question: with the start text as it was read at an earlier
//! start of the program, or else by reading it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anvillm_engine_strata::{self as strata, model_files, Config, Loaded, ThinkEffort};
use anyhow::Result;

use super::checksum;
use crate::storage::Storage;

/// Holds nothing but the start text that all chats with this setting share. Not the file of the
/// other engine.
pub fn file(effort: ThinkEffort) -> Option<PathBuf> {
    if cfg!(test) && std::env::var_os("ANVILLM_WINDOW_DATA").is_none() {
        return None;
    }
    Some(Storage::default_folder()?.join(name(effort)))
}

fn name(effort: ThinkEffort) -> String {
    match effort {
        ThinkEffort::High => "start-text-strata.bin".to_owned(),
        other => format!("start-text-strata-{}.bin", other.word()),
    }
}

fn identity(file: &Path) -> Option<String> {
    let about = std::fs::metadata(file).ok()?;
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{}:{}", about.len(), changed.as_nanos()))
}

/// Everything the saved state depends on, the tokens themselves included.
fn key(kind: &str, config: &Config, start: &[u32], saved: &Path) -> Option<String> {
    let mut key = format!("program {}\n", identity(&std::env::current_exe().ok()?)?);
    for part in model_files::parts(&config.model) {
        let _ = writeln!(key, "model {} {}", part.display(), identity(&part)?);
    }
    let loading = (config.context, &config.cache_type_k, &config.cache_type_v, config.chunk, config.drafts);
    let saved_id = identity(saved)?;
    let saved_sum = checksum::of_file(saved)?;
    let _ = writeln!(key, "on the {kind}\n{loading:?}\nsaved {saved_id} {saved_sum:016x}\n{start:?}");
    Some(key)
}

/// `true`: the start text now lies in the file as the model knows it.
pub fn get_ready(
    loaded: &mut Loaded<'_, '_>,
    config: &Config,
    start: &[u32],
    file: Option<&Path>,
    closing: &dyn Fn() -> bool,
) -> Result<bool> {
    let about = file.map(|file| file.with_extension("key"));
    let kind = loaded.runner.kind();
    let debug = std::env::var_os("ANVILLM_DEBUG_TIMING").is_some();
    if let (Some(file), Some(about)) = (file, &about) {
        let fits = key(kind, config, start, file).is_some_and(|key| std::fs::read_to_string(about).is_ok_and(|old| old == key));
        if fits && strata::restore(loaded.runner, start, file) {
            if debug {
                eprintln!("[start] restored from the saved file");
            }
            return Ok(true);
        }
        if debug {
            eprintln!("[start] the saved file did not fit, or did not restore");
        }
    }
    let next = loaded.tokenizer.encode(loaded.family.begin())?;
    let read = strata::read_and_save(loaded.runner, start, next[0], file, closing);
    if closing() {
        return Ok(false);
    }
    let saved = read?;
    if let (Some(file), Some(about), true) = (file, &about, saved) {
        if let Some(key) = key(kind, config, start, file) {
            // Without it the next start only takes as long as this one.
            let _ = std::fs::write(about, key);
        }
    }
    if debug {
        eprintln!("[start] read the start text{}", if saved { " and saved it" } else { "" });
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_has_a_file_of_its_own() {
        let all = [ThinkEffort::Off, ThinkEffort::Low, ThinkEffort::High, ThinkEffort::XHigh].map(name);
        assert!(all.iter().enumerate().all(|(at, one)| !all[..at].contains(one)), "{all:?}");
    }

    #[test]
    fn a_changed_start_text_has_another_key() {
        let folder = std::env::temp_dir().join(format!("anvillm-start-key-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let model = folder.join("model.gguf");
        let saved = folder.join("start.bin");
        std::fs::write(&model, b"model").unwrap();
        std::fs::write(&saved, b"saved state").unwrap();
        let config = Config { model, ..Config::default() };
        let normal = key("card", &config, &[1, 2, 3], &saved).unwrap();
        assert_eq!(key("card", &config, &[1, 2, 3], &saved), Some(normal.clone()));
        assert_ne!(key("card", &config, &[1, 2, 9], &saved), Some(normal));
        assert!(key("card", &config, &[1, 2, 3], &folder.join("absent.bin")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
