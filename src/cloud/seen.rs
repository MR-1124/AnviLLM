//! Which service has seen a chat. Another one only gets it after the user's yes.

use std::hash::{BuildHasher, RandomState};

use crate::app::{App, Chat};
use crate::welcome;

/// Whether the chat was sent to this service before.
fn knows(chat: &Chat, origin: &str, host: &str) -> bool {
    match chat.shared.as_deref() {
        // Chats from before 0.39 only have the name of the host.
        Some(known) if !known.contains("://") => known == host,
        known => known == Some(origin),
    }
}

impl App {
    /// The service in use, if this chat has something in it that it has not got yet.
    pub(super) fn unseen_by(&self) -> Option<String> {
        let (host, origin) = (self.model.cloud()?, self.model.origin()?);
        let chat = &self.chats[self.current];
        let known = chat.messages.is_empty() || welcome::is_all(&chat.messages) || knows(chat, origin, host);
        (!known).then(|| host.to_owned())
    }

    /// The service in use may have the chat on screen, from now on.
    pub(super) fn share(&mut self) {
        self.chats[self.current].shared = self.model.origin().map(str::to_owned);
    }

    /// The model in use is about to read the chat on screen.
    pub fn note_who_reads(&mut self) {
        if self.model.origin().is_some() {
            let chat = &mut self.chats[self.current];
            self.model.conversation = chat.conversation.get_or_insert_with(random_name).clone();
        }
        self.share();
    }
}

/// Says nothing about the user, the chat or the time.
pub(super) fn random_name() -> String {
    // Every `RandomState` has new random numbers from the system in it.
    let number = || RandomState::new().hash_one(0_u8);
    format!("{:016x}{:016x}", number(), number())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::Service;

    #[test]
    fn only_the_same_service_knows_a_chat() {
        let seen = |by: &str, now: &str| {
            let (by, now) = (Service::new(by, "m"), Service::new(now, "m"));
            let mut chat = Chat::new(None);
            assert!(!knows(&chat, &now.origin(), &now.host()));
            chat.shared = Some(by.origin());
            knows(&chat, &now.origin(), &now.host())
        };
        assert!(seen("https://api.a.b/v1", "https://API.a.b:443/v2"));
        assert!(!seen("http://127.0.0.1:4001/v1", "http://127.0.0.1:4002/v1"), "two engines on this computer");
        assert!(!seen("https://api.a.b/v1", "https://a.b/v1"));
    }

    #[test]
    fn an_older_chat_does_not_ask_again() {
        let mut chat = Chat::new(None);
        chat.shared = Some("a.b".to_owned());
        assert!(knows(&chat, "https://api.a.b:443", "a.b"));
        assert!(!knows(&chat, "https://c.d:443", "c.d"));
    }
}
