use serde_json::json;

use super::list::all;
use super::*;

fn flags(line: &str) -> Result<Values, String> {
    flags::read(line.split_whitespace().map(str::to_owned))
}

#[test]
fn flags_have_the_names_of_llama_cpp() {
    let line = "-c 16384 --n-cpu-moe 20 -ub=512 --no-mmproj-offload -n -1 --temperature 0 --spec-type none -ctk f16";
    let values = flags(line).unwrap();
    let expected = [
        ("ctx-size", json!(16384)), ("n-cpu-moe", json!(20)), ("ubatch-size", json!(512)),
        ("mmproj-offload", json!(false)), ("predict", json!(-1)), ("temp", json!(0.0)),
        ("spec-type", json!("none")), ("cache-type-k", json!("f16")),
    ];
    assert_eq!(values, expected.into());
    assert_eq!(flags("--state idle --chats 500 --simulated").unwrap(), Values::new(), "those are the window's");
}

#[test]
fn a_wrong_flag_says_what_is_wrong() {
    for (line, part) in [
        ("--ctxsize 5", "--ctxsize, which it doesn't know"),
        ("-c lots", "-c needs a whole number from 4096 to 1048576, not “lots”"),
        ("--ctx-size 12", "--ctx-size needs a whole number"),
        ("--temp", "--temp needs a number from 0 to 5"),
        ("--flash-attn yes", "needs one of auto, on, off, not “yes”"),
        ("16384", "16384, which it doesn't know"),
    ] {
        let problem = flags(line).unwrap_err();
        assert!(problem.contains(part), "{problem}");
    }
}

#[test]
fn a_flag_wins_over_the_file_and_the_file_over_the_default() {
    let file = file::understand(r#"{"ctx-size": 8192, "temp": 0.2}"#).unwrap();
    let options = Options { file, flags: flags("--ctx-size 16384").unwrap() };
    assert_eq!(options.whole("ctx-size"), Some(16384));
    assert_eq!(options.part("temp"), Some(0.2));
    assert_eq!(options.whole("top-k"), None);
    assert!(options.by_flag("ctx-size") && options.in_file("ctx-size") && !options.by_flag("temp"));
}

#[test]
fn files_with_the_older_names_still_work() {
    let old = r#"{"name": "Qwen", "model": "C:\\a.gguf", "pictures": "b.gguf", "pictures_on_card": false,
        "context_tokens": 16384, "expert_cache_mib": 2048, "ram_expert_layers": 30, "micro_batch": 512}"#;
    let new = r#"{"alias": "Qwen", "model": "C:\\a.gguf", "mmproj": "b.gguf", "mmproj-offload": false,
        "ctx-size": 16384, "moe-cache-mib": 2048, "n-cpu-moe": 30, "ubatch-size": 512}"#;
    assert_eq!(file::understand(&format!("\u{feff}{old}")).unwrap(), file::understand(new).unwrap());
}

#[test]
fn a_mistake_in_the_file_is_named() {
    for (text, part) in [
        (r#"{"contxt": 1}"#, "there is no setting “contxt”"),
        (r#"{"ctx-size": "big"}"#, "“ctx-size” needs a whole number from 4096 to 1048576, not \"big\""),
        (r#"{"ctx-size": 8192, "context_tokens": 8192}"#, "in the file twice"),
        (r#"{"temp": 9}"#, "“temp” needs a number from 0 to 5"),
        ("{", "line 1"),
    ] {
        let problem = file::understand(text).unwrap_err();
        assert!(problem.contains(part), "{problem}");
    }
}

#[test]
fn what_is_saved_is_read_again() {
    let folder = std::env::temp_dir().join(format!("anvillm-options-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let place = folder.join("anvillm-model.json");
    assert_eq!(file::read(&place), Ok(Values::new()), "nothing is set without a file");
    let values = file::understand(r#"{"top-p": 0.9, "model": "C:\\å \"b\".gguf", "mmproj-offload": true}"#).unwrap();
    for values in [values, Values::new()] {
        file::write(&place, &values).unwrap();
        assert_eq!(file::read(&place), Ok(values));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn values_have_to_fit_together() {
    let with = |line: &str| Options { file: Values::new(), flags: flags(line).unwrap() }.check();
    assert_eq!(with(""), Ok(()));
    assert_eq!(with("-ub 4096"), Ok(()), "the batch grows with it");
    assert_eq!(with("-fa off").unwrap_err().setting, "flash-attn");
    assert_eq!(with("-fa off -ctv f16"), Ok(()));
    assert_eq!(with("-b 512").unwrap_err().setting, "batch-size");
    assert_eq!(with("-c 4096 -ub 8192").unwrap_err().setting, "ubatch-size");
}

#[test]
fn only_values_that_need_it_wait_for_loading() {
    let with = |line: &str| Options { file: Values::new(), flags: flags(line).unwrap() };
    assert!(with("--temp 1 --top-k 5").changed(&with(""), Used::LoadedAgain).is_empty());
    assert_eq!(with("--temp 1 -c 8192 -t 4").changed(&with("-c 8192"), Used::LoadedAgain).len(), 1);
    assert!(with("--no-preheat").changed(&with(""), Used::LoadedAgain).is_empty());
    assert_eq!(with("--no-preheat").changed(&with(""), Used::NewStart).len(), 1);
    // Back at the default is no change.
    assert!(with("--preheat").changed(&with(""), Used::NewStart).is_empty());
}

/// Every name once, and every default one that could be set.
#[test]
fn the_list_is_in_order() {
    let mut names: Vec<String> = Vec::new();
    for setting in all() {
        names.push(setting.flag());
        names.extend(setting.short.iter().map(|flag| (*flag).to_owned()));
        names.extend(setting.old.filter(|old| *old != setting.name).map(str::to_owned));
        assert!(setting.default.is_empty() || setting.read(setting.default).is_ok(), "{}", setting.name);
        assert!(help::text().contains(&setting.flag()));
    }
    let count = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), count);
}
