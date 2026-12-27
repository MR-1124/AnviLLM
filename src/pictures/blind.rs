//! Says why the model can't look at pictures. Without that it may write about a picture that it
//! never got, and nobody would know.

use crate::app::App;
use crate::options::Options;

const WHERE: &str = "Choose it in Settings (Ctrl+,) under “File for pictures”, then load the model again";

/// What is wrong with the setting, if anything is.
fn missing(options: &Options) -> Option<String> {
    match options.path("mmproj") {
        None => Some(format!("no file for pictures is chosen. {WHERE}")),
        Some(file) if !file.is_file() => Some(format!("its file for pictures is not at {}. {WHERE}", file.display())),
        Some(_) => None,
    }
}

impl App {
    /// `None` when it can, or when nobody knows yet.
    pub fn blind(&self) -> Option<String> {
        if self.model.simulated() || self.model.info().is_some_and(|info| info.pictures) {
            return None;
        }
        if self.model.cloud().is_some() {
            return self.model.info().map(|_| "it is set up without pictures".to_owned());
        }
        // Loading takes a while. What it will lack can be said now.
        let missing = missing(&Options::read().ok()?);
        let loaded = self.model.info().map(|_| "it was loaded without its file for pictures. Load it again".to_owned());
        missing.or(loaded)
    }

    /// For the line below an answer: pictures of this chat that the model did not get.
    pub fn unseen(&self) -> Option<String> {
        let count = self.stats.unseen;
        let messages = &self.chats[self.current].messages;
        let question = messages.iter().rfind(|message| message.from_user)?;
        match self.blind().filter(|_| !question.pictures.is_empty() && count > 0) {
            Some(why) => Some(format!("The model did not see your picture: {why}")),
            None if count > 0 => Some(format!("The model no longer sees {count} earlier picture(s) of this chat")),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_missing() {
        let mut options = Options::default();
        assert!(missing(&options).unwrap().contains("no file for pictures is chosen"));
        options.set("mmproj", "gone/mmproj-BF16.gguf".into());
        assert!(missing(&options).unwrap().contains("mmproj-BF16.gguf"));
        options.set("mmproj", std::env::current_exe().unwrap().to_string_lossy().into());
        assert_eq!(missing(&options), None);
    }
}
