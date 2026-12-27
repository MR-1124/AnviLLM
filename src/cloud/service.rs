//! A cloud model the user has added.

use serde::{Deserialize, Serialize};

use super::address::Address;

/// Only for the tests. The window has no address of its own to offer.
#[cfg(test)]
pub const COMMAND_CODE: &str = "https://api.commandcode.ai/provider/v1";
/// When a service does not say how much fits.
const USUAL_CONTEXT: usize = 128_000;

/// Saved with the settings. The key is not part of it, see `key.rs`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Service {
    pub address: String,
    /// What the service calls the model.
    pub model: String,
    pub name: String,
    pub context: usize,
    /// It can look at pictures.
    pub pictures: bool,
    /// Only use providers that keep nothing. Command Code offers this.
    pub private: bool,
}

impl Service {
    /// A model of which only the name is known.
    pub fn new(address: &str, model: &str) -> Self {
        // This one is known from the start, because it is the first that was asked for.
        let flash = model == "deepseek/deepseek-v4.1-flash";
        Self {
            address: address.to_owned(),
            model: model.to_owned(),
            name: name_of(model),
            context: if flash { 1_000_000 } else { USUAL_CONTEXT },
            pictures: flash,
            private: true,
        }
    }

    pub fn place(&self) -> Result<Address, String> {
        Address::read(&self.address)
    }

    /// The service itself, for what one may know and another may not. A name alone could mean two.
    pub fn origin(&self) -> String {
        self.place().map(|address| address.origin()).unwrap_or_default()
    }

    /// Where the chat goes, as the user reads it.
    pub fn host(&self) -> String {
        self.place().map(|address| address.host.trim_start_matches("api.").to_owned()).unwrap_or_default()
    }
}

/// Command Code, which has a switch for providers that keep nothing and words of its own for thinking.
pub fn is_command_code(address: &str) -> bool {
    Address::read(address).is_ok_and(|address| address.host.ends_with("commandcode.ai"))
}

/// "deepseek/deepseek-v4.1-flash" as "DeepSeek V4.1 Flash".
fn name_of(model: &str) -> String {
    let last = model.rsplit('/').next().unwrap_or(model);
    let words = last.split(['-', '_', ':']).filter(|word| !word.is_empty()).map(|word| match word {
        "deepseek" => "DeepSeek".to_owned(),
        "gpt" | "glm" => word.to_uppercase(),
        _ => {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        }
    });
    words.collect::<Vec<String>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_gets_a_readable_name() {
        assert_eq!(name_of("deepseek/deepseek-v4.1-flash"), "DeepSeek V4.1 Flash");
        assert_eq!(name_of("gpt-5-6-luna"), "GPT 5 6 Luna");
        let service = Service::new(COMMAND_CODE, "claude-sonnet-5-6");
        assert_eq!((service.host().as_str(), service.context), ("commandcode.ai", USUAL_CONTEXT));
        assert!(is_command_code(COMMAND_CODE) && !is_command_code("https://api.openai.com/v1"));
    }
}
