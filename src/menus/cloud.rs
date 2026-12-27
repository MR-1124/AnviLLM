//! The part of the model's menu that lists the models, and the question before an old chat goes
//! to a cloud service.

use super::actions::Action;
use super::{entry, heading, show, Entry, Kind, Menu};
use crate::app::{App, Shared};
use crate::cloud::place::is_here;
use crate::engine;
use crate::AppWindow;

pub(super) fn models(app: &App) -> Vec<Entry> {
    let active = app.cloud.active;
    let here = if active.is_none() { app.model.name().to_owned() } else { engine::chosen().name() };
    let mut entries = vec![
        heading("On this computer"),
        Entry { checked: active.is_none(), ..entry(&here, "", Action::UseModel(None)) },
    ];
    let services = |cloud: bool| {
        let all = app.cloud.services.iter().enumerate();
        all.filter(move |(_, service)| is_here(&service.host()) != cloud).map(move |(at, service)| Entry {
            checked: active == Some(at),
            cloud,
            hint: service.host().into(),
            ..entry(&service.name, "", Action::UseModel(Some(at)))
        })
    };
    entries.extend(services(false));
    entries.push(heading("In the cloud"));
    entries.extend(services(true));
    if let Some(at) = active {
        entries.push(entry("Settings of this model", "", Action::CloudSettings(Some(at))));
    }
    entries.push(entry("Add a cloud model or local engine", "", Action::CloudSettings(None)));
    entries
}

/// The harmless choice comes first, so it is the one that Enter takes.
pub fn ask_before_sending(ui: &AppWindow, app: &Shared, host: &str) {
    let cloud = !is_here(host);
    let entries = vec![
        heading(match cloud {
            true => "This chat has things that never left this computer.",
            false => "Your engine has not seen this chat yet.",
        }),
        entry("Send only this message, in a new chat", "", Action::SendInNewChat),
        Entry {
            cloud,
            ..entry(&format!("Send this whole chat to {host}"), "", Action::SendAll)
        },
        entry("Cancel", "", Action::Close),
    ];
    show(ui, app, Some(Menu { kind: Kind::Cloud, at: 1, entries, side: None }));
}
