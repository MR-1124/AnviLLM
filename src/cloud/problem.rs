//! Says in plain words why a service did not answer.

use serde_json::Value;

use super::http::Failure;
use super::key::Key;
use super::place::is_here;
use crate::options::Options;

const LONGEST: usize = 240;

/// There was no answer, or it broke off.
pub fn failed(failure: Failure, host: &str) -> String {
    match failure {
        Failure::Offline | Failure::NotReached if is_here(host) => {
            format!("Nothing answers at {host}. Is your engine running, and is the port right?")
        }
        Failure::Offline => format!("No internet, or {host} can't be found{}", but_here("works without internet")),
        Failure::NotReached => format!("{host} can't be reached. Is the internet on?"),
        Failure::Slow => format!("{host} took too long to answer. Try again"),
        Failure::NotSafe => format!("{host} could not prove who it is, so nothing was sent"),
        Failure::Broken => format!("The connection to {host} broke off. Try again"),
        Failure::Other(number) => format!("The system could not reach {host} (error {number})"),
    }
}

/// What is good about the model on this computer, if there is one.
fn but_here(good: &str) -> String {
    let name = Options::read().ok().and_then(|options| options.model_name());
    name.map_or(String::new(), |name| format!(". {name} {good}"))
}

/// The service answered with an error. What it says itself comes last, without the key.
pub fn refused(status: u16, body: &[u8], retry_after: Option<u32>, host: &str, key: Option<&Key>) -> String {
    let (code, message) = read(body);
    let known = match (status, code.as_str()) {
        (_, "cmd_zdr_no_providers") => {
            "Nobody offers this model without keeping data. You can allow the others in its settings".to_owned()
        }
        (_, "upgrade_required") => format!("Your plan at {host} does not include this"),
        (401, _) => format!("{host} does not accept this key"),
        (402, _) => format!("There is no credit left at {host}"),
        (404, _) | (_, "unsupported_model") => {
            format!("{host} does not know this model. Pick another one in the settings, Other models, Edit")
        }
        (413, _) => "This chat is too large to send. A new chat helps".to_owned(),
        (429, _) => {
            let when = retry_after.map_or(String::new(), |seconds| format!(", try again in {}", time(seconds)));
            format!("The limit of your plan at {host} is reached for now{when}{}", but_here("has no limits"))
        }
        (300..=399, _) => format!("{host} sent AnviLLM to another address. Check the address in its settings"),
        (500..=599, _) => format!("{host} has a problem right now. Try again in a moment"),
        _ => format!("{host} refused this (error {status})"),
    };
    // For these there is nothing to add.
    if message.is_empty() || matches!(status, 401 | 300..=399) || code == "cmd_zdr_no_providers" {
        return known;
    }
    let message = key.map_or(message.clone(), |key| key.take_out_of(&message));
    format!("{known}. It says: {message}")
}

/// Code and message, in the forms that are in use.
pub fn read(body: &[u8]) -> (String, String) {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let error = value.get("error").unwrap_or(&value);
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let code = [&error["code"], &error["type"]].into_iter().map(text).find(|code| !code.is_empty());
    let message = if error.is_string() { text(error) } else { text(&error["message"]) };
    let message = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = message.chars().take(LONGEST).collect();
    (code.unwrap_or_default(), if short.len() < message.len() { format!("{short}…") } else { short })
}

fn time(seconds: u32) -> String {
    match seconds {
        0..=90 => format!("{seconds} s"),
        91..=5_400 => format!("{} minutes", seconds.div_ceil(60)),
        _ => format!("{} hours", seconds.div_ceil(3_600)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_plain_words_without_the_key() {
        let key = Key::read("abc-123").unwrap();
        let say = |status, body: &str, retry| refused(status, body.as_bytes(), retry, "a.b", Some(&key));
        let wrong = say(401, r#"{"error":{"message":"Wrong key abc-123"}}"#, None);
        assert_eq!(wrong, "a.b does not accept this key");
        let limit = say(429, r#"{"error":{"message":"5-hour limit for abc-123","type":"rate_limit_error"}}"#, Some(3_000));
        assert!(limit.contains("try again in 50 minutes") && limit.ends_with("5-hour limit for [key]"));
        let private = say(422, r#"{"error":{"code":"cmd_zdr_no_providers","message":"x"}}"#, None);
        assert!(private.starts_with("Nobody offers this model without keeping data"));
        assert_eq!(say(502, "<html>", None), "a.b has a problem right now. Try again in a moment");
        assert!(failed(Failure::Offline, "a.b").starts_with("No internet, or a.b can't be found"));
        assert!(failed(Failure::NotReached, "localhost").starts_with("Nothing answers"));
    }
}
