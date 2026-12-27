//! The models that Auto tune can suggest. They stand in `data/models.json`, from the smallest to
//! the best, so another one is a few lines there and nothing here.

use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Clone, Deserialize)]
pub struct List {
    /// The site that the files come from.
    pub source: String,
    pub models: Vec<Model>,
    /// Made-up files are small, but are shown with the size of the real ones.
    #[serde(skip, default = "as_it_is")]
    pub shown: f64,
    /// The bytes that one connection gets at a time.
    #[serde(skip, default = "piece")]
    pub piece: u64,
}

fn as_it_is() -> f64 {
    1.0
}

/// With 8 connections, a line of 1 Gbit/s asks 1,200 times in 5 minutes. Hugging Face allows 3,000.
fn piece() -> u64 {
    32 << 20
}

#[derive(Clone, Deserialize)]
pub struct Model {
    /// What it is called in the window of AnviLLM.
    pub name: String,
    /// Tells apart the sizes of one model.
    pub version: String,
    /// Computers that it runs on: at least so many GB of RAM and of the graphics card's memory. 0: it needs no card.
    pub fits: Vec<(u64, u64)>,
    /// The first one is the one to open. The names of the others go with it.
    pub model: Vec<File>,
    pub pictures: Option<File>,
    /// Further settings, by their names in `src/options/list/`. Only what differs from the defaults.
    #[serde(default)]
    pub settings: Map<String, Value>,
}

#[derive(Clone, Deserialize)]
pub struct File {
    pub repo: String,
    /// Always the same version of the file, so that the hash stays right.
    pub commit: String,
    pub path: String,
    pub save_as: String,
    pub bytes: u64,
    pub sha256: String,
}

impl List {
    pub fn built_in() -> Self {
        serde_json::from_str(include_str!("../../data/models.json")).expect("the list of models is right, see the test")
    }

    pub fn address(&self, file: &File) -> String {
        format!("{}/{}/resolve/{}/{}", self.source, file.repo, file.commit, file.path)
    }
}

impl Model {
    pub fn files(&self) -> impl Iterator<Item = &File> {
        self.model.iter().chain(&self.pictures)
    }

    pub fn bytes(&self) -> u64 {
        self.files().map(|file| file.bytes).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::from_strata::download::local_name;
    use crate::options::GROUPS;

    #[test]
    fn the_list_is_right() {
        let list = List::built_in();
        assert!(list.source.starts_with("https://"));
        assert!(list.models.is_sorted_by_key(|model| model.model[0].bytes), "from the smallest to the best");
        let known: Vec<_> = GROUPS.iter().flat_map(|group| group.settings).map(|setting| setting.name).collect();
        for model in &list.models {
            assert!(!model.fits.is_empty());
            assert!(model.settings.keys().all(|name| known.contains(&name.as_str())), "{}", model.version);
            for file in model.files() {
                assert_eq!(local_name(&file.save_as), Some(file.save_as.as_str()));
                assert!(file.sha256.len() == 64 && file.commit.len() == 40 && file.bytes > 0);
                assert!(file.sha256.bytes().chain(file.commit.bytes()).all(|letter| letter.is_ascii_hexdigit()));
            }
            // The engine finds the second part by the name of the first.
            let count = model.model.len();
            if count == 1 {
                assert!(model.model[0].save_as.ends_with(".gguf") && !model.model[0].save_as.contains("-of-"));
                continue;
            }
            let stem = model.model[0].save_as.replace("-00001-", "-#-");
            for (at, file) in model.model.iter().enumerate() {
                assert_eq!(file.save_as, stem.replace("-#-", &format!("-{:05}-", at + 1)));
                assert!(file.save_as.ends_with(&format!("-of-{count:05}.gguf")));
            }
        }
        // Files with one name are one file, or one model would take the place of another.
        let files: Vec<_> = list.models.iter().flat_map(Model::files).collect();
        for file in &files {
            assert!(files.iter().all(|other| other.save_as != file.save_as || other.sha256 == file.sha256));
        }
    }
}
