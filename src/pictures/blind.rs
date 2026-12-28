//! Says why the model can't look at pictures. Without that it may write about a picture that it
//! never got, and nobody would know.

use crate::app::App;
use crate::options::Options;

const WHERE: &str = "Choose it in Settings (Ctrl+,) under “Vision file (mmproj)”, then reload the model";

/// What is wrong with the setting, if anything is.
fn missing(options: &Options) -> Option<String> {
    match options.path("mmproj") {
        None => Some(format!("no vision file is chosen. {WHERE}")),
        Some(file) if !file.is_file() => Some(format!("its vision file was not found at {}. {WHERE}", file.display())),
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
            return self.model.info().map(|_| "image input is turned off for it".to_owned());
        }
        // Loading takes a while. What it will lack can be said now.
        let missing = missing(&Options::read().ok()?);
        let loaded = self.model.info().map(|_| "it was loaded without its vision file. Reload it".to_owned());
        missing.or(loaded)
    }

    /// For the line below an answer: pictures of this chat that the model did not get.
    pub fn unseen(&self) -> Option<String> {
        let count = self.stats.unseen;
        let messages = &self.chats[self.current].messages;
        let question = messages.iter().rfind(|message| message.from_user)?;
        match self.blind().filter(|_| !question.pictures.is_empty() && count > 0) {
            Some(why) => Some(format!("The model did not see your image: {why}")),
            None if count > 0 => Some(format!("The model no longer sees {count} earlier image(s) in this chat")),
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
        assert!(missing(&options).unwrap().contains("no vision file is chosen"));
        options.set("mmproj", "gone/mmproj-BF16.gguf".into());
        assert!(missing(&options).unwrap().contains("mmproj-BF16.gguf"));
        options.set("mmproj", std::env::current_exe().unwrap().to_string_lossy().into());
        assert_eq!(missing(&options), None);
    }
}
