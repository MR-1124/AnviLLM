//! Asks a service which models it has. This only happens when the user presses the button for it.

use serde_json::Value;

use super::http::{self, Ask, Piece};
use super::key::Key;
use super::limits;
use super::problem;
use super::service::Service;

/// All models that can chat. This waits, so it needs a thread of its own.
pub fn find(service: &Service, key: Option<&Key>) -> Result<Vec<Service>, String> {
    let host = service.host();
    let headers = key.map(|key| ("Authorization", key.header())).into_iter().collect();
    let ask = Ask { address: service.place()?, method: "GET", path: "/models", headers, body: Vec::new() };
    let running = http::start(ask);
    let (mut status, mut wait, mut body) = (0, None, Vec::new());
    for piece in &running.pieces {
        match piece.map_err(|failure| problem::failed(failure, &host))? {
            Piece::Head { status: number, retry_after } => (status, wait) = (number, retry_after),
            Piece::Data(bytes) => limits::add(&mut body, &bytes, &host)?,
            Piece::End => break,
        }
    }
    if status != 200 {
        return Err(problem::refused(status, &body, wait, &host, key));
    }
    let list: Value = serde_json::from_slice(&body).unwrap_or_default();
    let list = list["data"].as_array().or(list["models"].as_array()).or(list.as_array());
    let models: Vec<Service> = list.into_iter().flatten().filter_map(|model| read(service, model)).collect();
    if models.is_empty() { Err(format!("{host} did not name any models")) } else { Ok(models) }
}

/// One line of the list. Services add different things to it, so all of them are optional.
fn read(service: &Service, about: &Value) -> Option<Service> {
    let id = about["id"].as_str()?;
    let has = |list: &Value, word: &str| {
        list.as_array().map(|list| list.iter().any(|entry| entry.as_str().is_some_and(|entry| entry.contains(word))))
    };
    if has(&about["supported_endpoints"], "chat") == Some(false) {
        return None;
    }
    let mut model = Service { private: service.private, ..Service::new(&service.address, id) };
    let sizes = [&about["context_length"], &about["context_window"], &about["max_context_length"], &about["limit"]["context"]];
    if let Some(size) = sizes.into_iter().find_map(Value::as_u64).filter(|&size| size > 0) {
        model.context = size as usize;
    }
    let inputs = [&about["input_modalities"], &about["architecture"]["input_modalities"], &about["modalities"]["input"]];
    if let Some(pictures) = inputs.into_iter().find_map(|list| has(list, "image")) {
        model.pictures = pictures;
    }
    Some(model)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_what_a_service_says_about_a_model() {
        let service = Service::new("https://a.b/v1", "");
        let found = read(&service, &json!({ "id": "x/one", "context_length": 200_000,
            "architecture": { "input_modalities": ["text", "image"] } })).unwrap();
        assert_eq!((found.name.as_str(), found.context, found.pictures), ("One", 200_000, true));
        assert!(read(&service, &json!({ "id": "jev", "supported_endpoints": ["/systemone"] })).is_none());
        assert!(read(&service, &json!({ "id": "two", "supported_endpoints": ["/chat/completions"] })).is_some());
        assert_eq!(read(&service, &json!({ "id": "plain" })).unwrap().context, 128_000);
    }
}
