//! The part of the model's menu that lists the models, and the question before an old chat goes
//! to a cloud service.

use super::actions::Action;
use super::{entry, heading, show, Entry, Kind, Menu};
use crate::app::{App, Shared};
use crate::cloud::place::is_here;
use crate::engine;
use crate::{unloading, AppWindow, UnloadButton};

pub(super) fn models(app: &App) -> Vec<Entry> {
    let active = app.cloud.active;
    let here = if active.is_none() { app.model.name().to_owned() } else { engine::chosen().name() };
    let loaded = active.is_none() && !app.model.is_unloaded();
    let mut entries =
        vec![heading("On this computer"), Entry { checked: loaded, ..entry(&here, "", Action::UseModel(None)) }];
    match unloading::offered(app) {
        UnloadButton::Unload => entries.push(entry("Unload model", "Frees up memory", Action::Unload)),
        UnloadButton::Load => entries.push(entry("Reload model", "", Action::Unload)),
        UnloadButton::Hidden => {}
    }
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
        entries.push(entry("Settings for this model", "", Action::CloudSettings(Some(at))));
    }
    entries.push(entry("Add a cloud model or local server", "", Action::CloudSettings(None)));
    entries
}

/// The harmless choice comes first, so it is the one that Enter takes.
pub fn ask_before_sending(ui: &AppWindow, app: &Shared, host: &str) {
    let cloud = !is_here(host);
    let entries = vec![
        heading(match cloud {
            true => "This chat has content that has never left this computer.",
            false => "Your server has not seen this chat yet.",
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
