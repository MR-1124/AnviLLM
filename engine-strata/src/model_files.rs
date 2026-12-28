//! The files that a model lies in.

use std::path::{Path, PathBuf};

/// The file itself, or all parts of a model named `-00001-of-0000N.gguf`.
pub fn parts(first: &Path) -> Vec<PathBuf> {
    let split = || {
        let (start, total) = first.file_name()?.to_str()?.strip_suffix(".gguf")?.rsplit_once("-of-")?;
        let (name, _) = start.rsplit_once('-')?;
        let count = total.parse::<usize>().ok().filter(|_| total.len() == 5)?;
        Some((1..=count).map(|part| first.with_file_name(format!("{name}-{part:05}-of-{total}.gguf"))).collect())
    };
    split().unwrap_or_else(|| vec![first.to_owned()])
}

/// The bytes of all of them together. `None` when one is missing.
pub fn size(first: &Path) -> Option<u64> {
    parts(first).iter().map(|part| Some(std::fs::metadata(part).ok()?.len())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_all_parts_of_a_model() {
        let names = ["m/x-Q4-00001-of-00002.gguf", "m/x-Q4-00002-of-00002.gguf"].map(PathBuf::from);
        assert_eq!(parts(&names[0]), names);
        assert_eq!(parts(Path::new("m/out-of-ideas.gguf")), [PathBuf::from("m/out-of-ideas.gguf")]);
    }

    #[test]
    fn counts_all_parts_or_says_nothing() {
        let folder = std::env::temp_dir().join(format!("anvillm-model-size-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let first = folder.join("x-00001-of-00002.gguf");
        std::fs::write(&first, [0; 5]).unwrap();
        assert_eq!(size(&first), None);
        std::fs::write(folder.join("x-00002-of-00002.gguf"), [0; 7]).unwrap();
        assert_eq!(size(&first), Some(12));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
