//! Tells the model which tools there are, and keeps which server each of them belongs to.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::schema::parameters;
use super::secrets::Values;
use super::server::{Listed, Server};
use crate::tools::added::{self, Offer, BETWEEN};
use crate::tools::hidden::harmless;

/// Services take no longer names.
const LONGEST_NAME: usize = 64;
/// A tool that explains itself at such length would leave no room for the chat.
const LONGEST_ABOUT: usize = 4000;
pub(super) const LARGEST: usize = 24_000;

#[derive(Clone)]
pub struct Route {
    pub server: Arc<Server>,
    /// By the server's own name for it.
    pub tool: String,
    /// False once this publication is replaced, even on another thread.
    pub(super) alive: Arc<AtomicBool>,
}

pub type Routes = HashMap<String, Route>;

/// `None` for a tool that can't be used.
fn offer(server: &Server, tool: &Listed, values: &Values) -> Option<Offer> {
    let name = exposed_name(server, tool)?;
    // A value that the server has configured never reaches the model through a description.
    let about: String = values.take_out_of(tool.description.trim().to_owned()).chars().take(LONGEST_ABOUT).collect();
    let offer = Offer { name, description: harmless(&about), parameters: parameters(&tool.schema, values)? };
    (offer.letters() < LARGEST).then_some(offer)
}

fn plain_name(server: &Server, tool: &Listed) -> String {
    let fits = |letter: char| if letter.is_ascii_alphanumeric() || "_-".contains(letter) { letter } else { '_' };
    server.name.chars().chain(BETWEEN.chars()).chain(tool.name.chars().map(fits)).take(LONGEST_NAME).collect()
}

/// A unique name for each tool of the server, even when two original names become alike.
fn exposed_name(server: &Server, tool: &Listed) -> Option<String> {
    if tool.name.is_empty() || server.tools.iter().filter(|other| other.name == tool.name).count() > 1 {
        return None;
    }
    let base = plain_name(server, tool);
    let clashes = server.tools.iter().filter(|other| plain_name(server, other) == base).count() > 1;
    if !clashes {
        return Some(base);
    }
    let tag = tag_of(&format!("{}\0{}", server.name, tool.name));
    let suffix = format!("_{tag:08x}");
    let head: String = base.chars().take(LONGEST_NAME - suffix.len()).collect();
    Some(format!("{head}{suffix}"))
}

/// FNV-1a, to tell apart two names that differ before normalization.
fn tag_of(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// Letters that the model reads for this tool in every chat, or `None` when it can't be used.
pub fn letters(server: &Server, tool: &Listed) -> Option<usize> {
    offer(server, tool, &Values::present(server)).map(|offer| offer.letters())
}

/// Tools of servers that are on. The model hears of these and no others.
pub fn publish<'a>(servers: impl Iterator<Item = &'a Server>) -> Routes {
    let mut routes = Routes::new();
    let mut offers = Vec::new();
    let alive = Arc::new(AtomicBool::new(true));
    for server in servers.filter(|server| server.on) {
        let shared = Arc::new(Server { tools: Vec::new(), left_out: Vec::new(), ..server.clone() });
        let values = Values::present(server);
        for tool in server.tools.iter().filter(|tool| server.uses(tool)) {
            let Some(offer) = offer(server, tool, &values).filter(|offer| !routes.contains_key(&offer.name)) else { continue };
            routes.insert(offer.name.clone(), Route { server: shared.clone(), tool: tool.name.clone(), alive: alive.clone() });
            offers.push(offer);
        }
    }
    added::offer(offers);
    routes
}
