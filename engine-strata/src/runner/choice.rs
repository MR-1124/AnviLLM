//! Card or processor, before anything is loaded.

use crate::config::RunOn;
use crate::{model_files, Config};

/// Larger ones would take minutes for an answer on a processor, so without a card they are refused as before.
const MOST_BYTES: u64 = 10_000_000_000;

/// `card`: whether there is one that the engine can use. Only asked when it matters.
pub fn on_processor(config: &Config, card: impl FnOnce() -> bool) -> bool {
    match config.run_on {
        RunOn::Card => false,
        RunOn::Processor => true,
        RunOn::Automatic => model_files::size(&config.model).is_some_and(|bytes| bytes <= MOST_BYTES) && !card(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_model_runs_without_a_card() {
        let model = std::env::temp_dir().join(format!("anvillm-run-on-{}.gguf", std::process::id()));
        let file = std::fs::File::create(&model).unwrap();
        let with = |run_on| Config { run_on, model: model.clone(), ..Config::default() };
        file.set_len(MOST_BYTES).unwrap();
        assert!(on_processor(&with(RunOn::Automatic), || false));
        assert!(!on_processor(&with(RunOn::Automatic), || true));
        assert!(on_processor(&with(RunOn::Processor), || panic!("not asked")));
        assert!(!on_processor(&with(RunOn::Card), || panic!("not asked")));
        file.set_len(MOST_BYTES + 1).unwrap();
        assert!(!on_processor(&with(RunOn::Automatic), || panic!("too large to ask")));
        std::fs::remove_file(&model).unwrap();
        assert!(!on_processor(&with(RunOn::Automatic), || false), "no file");
    }
}
