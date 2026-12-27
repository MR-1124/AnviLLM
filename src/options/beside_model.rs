//! Finds the file for pictures of a model that is new here, in the folder of the model. Without it
//! the model can't look at pictures, and nothing else tells the user that one is missing.

use std::path::{Path, PathBuf};

/// Endings that only say how the numbers are stored.
const TYPES: [&str; 6] = ["bf16", "f16", "f32", "q8_0", "q8", "fp16"];
/// Names that say nothing about the model.
const PLAIN: [&str; 3] = ["", "model", "vision"];

fn name_of(file: &Path) -> String {
    file.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// The model that a file for pictures names: "qwen4-35b-a3b-ud" of "mmproj-Qwen4-35B-A3B-UD-BF16.gguf".
fn named_model(name: &str) -> String {
    let ends = |letter: char| matches!(letter, '-' | '_' | '.');
    let name = name.trim_end_matches(".gguf").replacen("mmproj", "", 1).replace("--", "-");
    let name = name.trim_matches(ends);
    let name = TYPES.iter().find_map(|kind| name.strip_suffix(kind)).unwrap_or(name);
    name.trim_matches(ends).to_owned()
}

/// Without the "-00001-of-00002" of a model in parts.
fn without_part(name: &str) -> &str {
    let name = name.trim_end_matches(".gguf");
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let part = name.rsplit_once("-of-").and_then(|(before, all)| Some((before.rsplit_once('-')?, all)));
    match part {
        Some(((model, one), all)) if number(one) && number(all) => model,
        _ => name,
    }
}

/// "qwen4-35b" of "qwen4-35b-a3b-ud-q4_k_xl.gguf": the same model in another size begins like this too.
fn beginning(name: &str) -> Vec<&str> {
    without_part(name).split('-').take(2).collect()
}

/// Only when it is clear which one belongs to the model: the eyes of another one give nonsense.
fn choose<'a>(model: &str, names: &'a [String]) -> Option<&'a String> {
    let (mut eyes, models): (Vec<_>, Vec<_>) = names.iter().partition(|name| name.contains("mmproj"));
    eyes.sort();
    let belongs = |name: &String| {
        let named = named_model(name);
        let rest = model.strip_prefix(named.as_str());
        !PLAIN.contains(&named.as_str()) && rest.is_some_and(|rest| rest.starts_with(['-', '_', '.']))
    };
    let longest = eyes.iter().filter(|name| belongs(name)).map(|name| named_model(name).len()).max();
    if let Some(longest) = longest {
        return eyes.into_iter().find(|name| belongs(name) && named_model(name).len() == longest);
    }
    // "mmproj-BF16.gguf" is for the one model of its folder.
    let one_model = models.iter().all(|other| beginning(other) == beginning(model));
    match eyes[..] {
        [only] if one_model && PLAIN.contains(&named_model(only).as_str()) => Some(only),
        _ => None,
    }
}

pub fn file_for_pictures(model: &Path) -> Option<PathBuf> {
    let files = std::fs::read_dir(model.parent()?).ok()?.flatten().map(|entry| entry.path());
    let files: Vec<_> = files.filter(|file| name_of(file).ends_with(".gguf")).collect();
    let names: Vec<_> = files.iter().map(|file| name_of(file)).collect();
    let chosen = choose(&name_of(model), &names)?;
    files.into_iter().find(|file| name_of(file) == *chosen).filter(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(model: &str, others: &[&str]) -> Option<String> {
        let names: Vec<_> = others.iter().chain(&[model]).map(|name| name.to_lowercase()).collect();
        choose(&model.to_lowercase(), &names).cloned()
    }

    #[test]
    fn takes_the_one_that_names_the_model() {
        let folder = [
            "mmproj-Qwen4-35B-A3B-UD-BF16.gguf",
            "mmproj-Qwen4-35B-A3B-GSQ-RCO-BF16.gguf",
            "Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf",
        ];
        let model = "Qwen4-35B-A3B-UD-Q4_K_XL-00001-of-00002.gguf";
        assert_eq!(chosen(model, &folder).as_deref(), Some("mmproj-qwen4-35b-a3b-ud-bf16.gguf"));
        assert_eq!(chosen("Qwen4-9B-Q4_K_M.gguf", &folder), None, "both are for others");
    }

    #[test]
    fn takes_a_plain_name_only_beside_one_model() {
        let model = "Qwen4-35B-A3B-UD-Q4_K_XL.gguf";
        let same = ["mmproj-BF16.gguf", "Qwen4-35B-A3B-UD-Q6_K_XL.gguf"];
        assert_eq!(chosen(model, &same).as_deref(), Some("mmproj-bf16.gguf"));
        assert_eq!(chosen(model, &["mmproj-BF16.gguf", "gemma-4-27b-Q4_K_M.gguf"]), None);
        assert_eq!(chosen(model, &["mmproj-BF16.gguf", "mmproj-F16.gguf"]), None);
        assert_eq!(chosen(model, &[]), None);
        // All parts of one model, also when its name says little.
        let parts = ["mmproj-BF16.gguf", "model-00002-of-00002.gguf"];
        assert_eq!(chosen("model-00001-of-00002.gguf", &parts).as_deref(), Some("mmproj-bf16.gguf"));
    }
}
