//! Sets everything for a model that has arrived, so that nobody has to know the settings. What
//! the user has set by hand stays: the settings of the model before this one are kept for it
//! (`src/options/per_model.rs`), and what was set before there was a model counts for this one.

use std::path::Path;

use serde_json::Value;

use super::models::Model;
use crate::options::{named, Options};
use crate::saved;

pub fn set_up(model: &Model, folder: &Path, cores: Option<usize>) -> Result<(), String> {
    let mut options = Options::read()?;
    if options.by_flag("model") {
        return Err("AnviLLM was started with --model, which overrides what is chosen here. Start it without that flag.".to_owned());
    }
    let path = |name: &str| Value::from(folder.join(name).to_string_lossy());
    let mut save = |name: &str, value: Value| options.save(named(name), Some(value)).map_err(|mistake| mistake.text);
    save("model", path(&model.model[0].save_as))?;

    let options = Options::read()?;
    let mut wanted = vec![("alias", Value::from(model.name.as_str()))];
    wanted.extend(model.pictures.iter().map(|file| ("mmproj", path(&file.save_as))));
    wanted.extend(model.settings.iter().map(|(name, value)| (name.as_str(), value.clone())));
    // Whatever is not here has a default that is right for every model, the context window too.
    for (name, value) in wanted.into_iter().filter(|(name, _)| !options.in_file(name) && !options.by_flag(name)) {
        save(name, value)?;
    }

    // One thread for each core of the processor. The speed test may find something better.
    cores.map_or(Ok(()), saved::start_with)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options;
    use crate::plan::Choice;
    use crate::setup::models::List;

    /// Beside the test program, as `Options` has it.
    #[test]
    fn sets_everything_and_leaves_what_was_set_by_hand() {
        let _alone = saved::ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
        let file = options::place().unwrap();
        let list = List::built_in();
        let mut large = list.models.iter().filter(|model| model.settings.is_empty());
        let (small, large) = (large.next().unwrap(), large.next().unwrap());
        let folder = std::env::temp_dir().join("models");
        let model = |model: &Model| folder.join(&model.model[0].save_as);

        std::fs::write(&file, r#"{"temp": 0.3}"#).unwrap();
        set_up(small, &folder, Some(4)).unwrap();
        let options = Options::read().unwrap();
        assert_eq!(options.path("model"), Some(model(small)));
        assert_eq!((options.text("alias"), options.whole("threads")), (Some("Qwen4 35B-A3B"), Some(4)));
        assert!(options.text("mmproj").unwrap().ends_with(&small.pictures.as_ref().unwrap().save_as));
        assert_eq!(options.part("temp"), Some(0.3), "set before there was a model");
        assert!(!options.in_file("ctx-size") && !saved::is_tuned());
        let guesses = 1;
        saved::keep(Choice { threads: 4, guesses }, Choice { threads: 3, guesses }).unwrap();
        assert!(saved::is_tuned());
        saved::put_back().unwrap();
        assert_eq!((Options::read().unwrap().whole("threads"), saved::is_tuned()), (Some(4), false), "the ones for this processor");

        let mut options = Options::read().unwrap();
        options.save(named("alias"), Some("Mine".into())).unwrap();
        options.save(named("ctx-size"), Some(16384.into())).unwrap();
        set_up(large, &folder, Some(4)).unwrap();
        let options = Options::read().unwrap();
        assert_eq!((options.path("model"), options.text("alias")), (Some(model(large)), Some("Qwen4 35B-A3B")));
        assert!(!options.in_file("ctx-size"), "that was for the other model");
        set_up(small, &folder, Some(4)).unwrap();
        let options = Options::read().unwrap();
        assert_eq!((options.text("alias"), options.whole("ctx-size")), (Some("Mine"), Some(16384)), "all back");

        // One that differs from the defaults brings its own settings.
        let own = &list.models[0];
        set_up(own, &folder, Some(4)).unwrap();
        let options = Options::read().unwrap();
        for (name, value) in &own.settings {
            assert_eq!(options.get(name), Some(value), "{name}");
        }

        std::fs::remove_file(&file).unwrap();
        std::fs::remove_file(file.with_file_name("anvillm-other-models.json")).unwrap();
        std::fs::remove_file(file.with_file_name("anvillm-tune.json")).unwrap();
    }
}
