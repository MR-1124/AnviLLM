//! What the MCP form stores in the key store, and how it takes it back.

use crate::mcp::{clean_name, secrets, Server};

use super::form::{Values, SAVED};

/// What a save stored, so that it can be taken back when the list can't be saved.
#[derive(Debug)]
pub(super) struct Kept {
    pub(super) server: Server,
    /// Each value that was written, and what the store had before.
    pub(super) before: Vec<(String, Option<String>)>,
    /// The old configuration's values that go once the list is saved.
    pub(super) forget: Vec<(String, String)>,
}

pub(super) fn put_back(server: &str, before: &[(String, Option<String>)]) {
    for (name, old) in before {
        match old {
            Some(value) => {
                let _ = secrets::save(server, name, value);
            }
            None => secrets::forget(server, name),
        }
    }
}

/// Forgets old values only after the list is saved, and not ones the final list still uses.
pub(super) fn forget_old(kept: &[Kept]) {
    for one in kept {
        for (server, name) in &one.forget {
            let used = kept.iter().any(|other| other.server.name == *server && other.server.values.contains(name));
            if !used {
                secrets::forget(server, name);
            }
        }
    }
}

/// Puts the values in their store, and takes over what the form doesn't show.
pub(super) fn keep_values(mut server: Server, values: &Values, old: Option<&Server>) -> Result<Kept, String> {
    server.name = clean_name(&server.name);
    if let Some(old) = old {
        server.on = old.on;
        server.folder.clone_from(&old.folder);
        server.left_out.clone_from(&old.left_out);
    }
    // Everything is checked before anything is stored.
    let (mut names, mut writes) = (Vec::new(), Vec::new());
    for (name, value) in values {
        names.push(name.clone());
        let known = old.filter(|old| value == SAVED && old.values.contains(name));
        match known {
            Some(old) if old.name == server.name => {}
            Some(old) => {
                let moved = secrets::load(&old.name, name).ok_or_else(|| format!("Enter {name} again"))?;
                writes.push((name.clone(), moved));
            }
            None => {
                secrets::Values::check(name, value)?;
                writes.push((name.clone(), value.clone()));
            }
        }
    }
    server.values = names;
    // The cached tools stay only while what starts the server is the same.
    if let Some(old) = old.filter(|old| old.starts_like(&server)) {
        server.tools.clone_from(&old.tools);
    }
    let before: Vec<(String, Option<String>)> = writes.iter().map(|(name, _)| (name.clone(), secrets::load(&server.name, name))).collect();
    for (at, (name, value)) in writes.iter().enumerate() {
        if let Err(problem) = secrets::save(&server.name, name, value) {
            put_back(&server.name, &before[..at]);
            return Err(problem);
        }
    }
    let forget = old
        .into_iter()
        .flat_map(|old| old.values.iter().filter(|name| old.name != server.name || !server.values.contains(name)).map(move |name| (old.name.clone(), name.clone())))
        .collect();
    Ok(Kept { server, before, forget })
}
