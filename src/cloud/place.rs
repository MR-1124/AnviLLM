//! Where a model answers, and what the window says about that. An engine of the user's own on this
//! computer uses the same connection as a cloud service, but it is not one.

use super::Service;
use crate::app::App;

pub enum Place<'a> {
    /// AnviLLM's own engine.
    Own,
    /// Another engine on this computer, such as LM Studio.
    Here(&'a str),
    Cloud(&'a str),
}

/// The name of a computer that means this one.
pub fn is_here(host: &str) -> bool {
    ["localhost", "127.0.0.1"].contains(&host)
}

impl App {
    pub fn place(&self) -> Place<'_> {
        match self.model.cloud() {
            None => Place::Own,
            Some(host) if is_here(host) => Place::Here(host),
            Some(host) => Place::Cloud(host),
        }
    }
}

impl Place<'_> {
    pub fn is_cloud(&self) -> bool {
        matches!(self, Self::Cloud(_))
    }

    /// The line at the bottom while nothing is written. `own` is what it says for AnviLLM's engine.
    pub fn idle(&self, own: String) -> String {
        match self {
            Self::Own => own,
            Self::Here(host) => format!("On this computer · your engine at {host} answers"),
            Self::Cloud(host) => format!("In the cloud · this chat and the files it reads are sent to {host}"),
        }
    }

    /// The same while it works. `silence` is said when nothing has come for a while.
    pub fn working(&self, state: String, silence: Option<String>) -> String {
        match (self, silence) {
            (Self::Own, _) => state,
            (Self::Here(_), Some(silence)) => format!("On this computer · {silence}"),
            (Self::Here(host), None) => format!("{state} · on this computer, at {host}"),
            (Self::Cloud(_), Some(silence)) => format!("In the cloud · {silence}"),
            (Self::Cloud(host), None) => format!("{state} · in the cloud, at {host}"),
        }
    }

    /// Who wrote an answer, for the line below it.
    pub fn signature(&self, name: &str) -> String {
        match self {
            Self::Own => String::new(),
            Self::Here(host) => format!(" · {name} at {host}"),
            Self::Cloud(_) => format!(" · {name} in the cloud"),
        }
    }
}

/// Said when the user changes to this model.
pub fn change_notice(service: &Service) -> String {
    let host = service.host();
    match is_here(&host) {
        true => format!("From now on, your engine at {host} on this computer answers"),
        false => format!("From now on, what you send goes to {host}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_cloud_is_called_one() {
        let said = |place: Place| {
            [
                place.idle(String::new()),
                place.working("Writing".to_owned(), None),
                place.working("Writing".to_owned(), Some("no answer yet".to_owned())),
                place.signature("Some Model"),
            ]
        };
        for host in ["localhost", "127.0.0.1"] {
            assert!(is_here(host));
            assert!(said(Place::Here(host)).iter().all(|text| !text.to_lowercase().contains("cloud") && !text.contains("sent")));
        }
        assert!(said(Place::Cloud("a.b")).iter().all(|text| text.to_lowercase().contains("in the cloud")));
        assert!(!is_here("localhost.evil.example"));
        assert!(!change_notice(&Service::new("http://localhost:1234/v1", "some-model")).contains("goes to"));
        assert!(change_notice(&Service::new("https://a.b/v1", "some-model")).ends_with("goes to a.b"));
    }
}
