//! The section for the model on this computer. Its lines are the list in `src/options/`. A change
//! is saved at once; most of them wait until the model is loaded again.

use std::path::PathBuf;
use std::rc::Rc;

use slint::{ComponentHandle, Model as _, ModelRc, SharedString, VecModel};

use crate::app::{App, Shared};
use crate::connecting::{on, Handles};
use crate::options::{self, shown, Kind, Options, Setting, Used, GROUPS};
use crate::{cloud, dialogs, menus, AppWindow, ModelSetting, ModelSettings, SettingKind};

#[derive(Default)]
pub struct Page {
    /// What the model on this computer was loaded with.
    pub loaded: Options,
    /// The settings when the program started.
    pub started: Option<Options>,
    rows: Rc<VecModel<ModelSetting>>,
    /// What is being written into the field of a line.
    typed: Option<(usize, String)>,
    /// The line with a wrong value, and what is wrong.
    problem: Option<(usize, String)>,
}

fn settings() -> impl Iterator<Item = (&'static options::Group, usize, &'static Setting)> {
    GROUPS.into_iter().flat_map(|group| {
        group.settings.iter().filter(|setting| options::here::visible_here(setting)).enumerate()
            .map(move |(at, setting)| (group, at, setting))
    })
}

fn setting(row: usize) -> &'static Setting {
    settings().nth(row).expect("the row is on screen").2
}

pub fn connect(to: &Handles) {
    to.ui.global::<ModelSettings>().set_rows(ModelRc::from(to.app.borrow().model_page.rows.clone()));
    on!(to.ModelSettings.on_typed, |_ui, app, timers, row, text| {
        app.borrow_mut().model_page.typed = Some((row as usize, text.into()));
    });
    on!(to.ModelSettings.on_done, |ui, app, timers| {
        take_typed(&ui, &app);
    });
    on!(to.ModelSettings.on_choose, |ui, app, timers, row, value| choose(&ui, &app, row as usize, &value));
    on!(to.ModelSettings.on_choose_file, |ui, app, timers, row| choose_file(&ui, &app, row as usize));
    on!(to.ModelSettings.on_reset, |ui, app, timers, row| save(&ui, &app, row as usize, None));
    on!(to.ModelSettings.on_open_file, |ui, app, timers| open_file(&ui, &app));
    on!(to.ModelSettings.on_load, |ui, app, timers| {
        if app.borrow().busy {
            let wait = "Wait for the answer or stop it, then load the model again.";
            ui.global::<ModelSettings>().set_waiting(wait.into());
        } else if take_typed(&ui, &app) {
            cloud::load_again(&ui, &app, &timers);
            show(&ui, &app);
        }
    });
}

/// Bring the lines up to date.
pub fn show(ui: &AppWindow, app: &Shared) {
    let page = ui.global::<ModelSettings>();
    let app = app.borrow();
    let place = options::place().map(|place| place.display().to_string()).unwrap_or_default();
    page.set_file(place.into());
    let options = match Options::read() {
        Ok(options) => options,
        Err(problem) => {
            app.model_page.rows.set_vec(Vec::new());
            page.set_waiting(SharedString::new());
            page.set_restart(SharedString::new());
            return page.set_problem(problem.into());
        }
    };
    page.set_problem(SharedString::new());
    page.set_waiting(waiting(&app, &options).into());
    page.set_restart(restart(&app, &options).into());
    let rows = &app.model_page.rows;
    for (row, new) in lines(&app.model_page, &options).into_iter().enumerate() {
        // The fields of the other lines keep what is being written in them.
        match rows.row_data(row) {
            Some(old) if old == new => {}
            Some(_) => rows.set_row_data(row, new),
            None => rows.push(new),
        }
    }
}

fn waiting(app: &App, options: &Options) -> String {
    match options.changed(&app.model_page.loaded, Used::LoadedAgain).len() {
        _ if app.model.cloud().is_some() => String::new(),
        0 => String::new(),
        1 => "One change is used when the model is loaded again.".to_owned(),
        count => format!("{count} changes are used when the model is loaded again."),
    }
}

/// What a new start of the program will change.
fn restart(app: &App, options: &Options) -> String {
    let Some(started) = &app.model_page.started else {
        return String::new();
    };
    match options.changed(started, Used::NewStart)[..] {
        [] => String::new(),
        _ => "Close AnviLLM and start it again to use the change to Preheat.".to_owned(),
    }
}

fn lines(page: &Page, options: &Options) -> Vec<ModelSetting> {
    let line = |(row, (group, at, setting)): (usize, (&options::Group, usize, &Setting))| {
        let chosen = options.get(setting.name).map(shown);
        let choices: &[&str] = if let Kind::Choice(all) = setting.kind { all } else { &[] };
        let choices: Vec<SharedString> = choices.iter().map(|&choice| choice.into()).collect();
        let kind = match setting.kind {
            Kind::File => SettingKind::File,
            Kind::Choice(_) => SettingKind::Choice,
            Kind::Switch => SettingKind::Switch,
            _ => SettingKind::Text,
        };
        let field = kind == SettingKind::Text;
        let problem = page.problem.as_ref().filter(|(place, _)| *place == row).map(|(_, text)| text.clone());
        let gone = || options.path(setting.name).is_some_and(|file| !file.is_file());
        let problem = problem.or_else(|| (kind == SettingKind::File && gone()).then(|| "This file is not there.".to_owned()));
        ModelSetting {
            heading: if at == 0 { group.title.into() } else { SharedString::new() },
            note: note(group.used).into(),
            title: setting.title.into(),
            about: format!("{}{}", setting.about, options::here::note_here(setting)).into(),
            kind,
            value: chosen.unwrap_or_else(|| if field { "" } else { setting.default }.to_owned()).into(),
            choices: ModelRc::from(choices.as_slice()),
            hint: if setting.default.is_empty() { "Automatic" } else { setting.default }.into(),
            flag: if options.by_flag(setting.name) { setting.flag() } else { String::new() }.into(),
            problem: problem.unwrap_or_default().into(),
            reset: if options.in_file(setting.name) && !options.by_flag(setting.name) { back(setting) } else { String::new() }.into(),
            stamp: page.rows.row_data(row).map_or(0, |old| old.stamp),
        }
    };
    settings().enumerate().map(line).collect()
}

fn note(used: Used) -> &'static str {
    match used {
        Used::NextAnswer => "Used from the next answer on.",
        Used::LoadedAgain => "Used when the model is loaded again.",
        Used::NewStart => "Used when AnviLLM is started again.",
    }
}

/// The words for going back to the default.
fn back(setting: &Setting) -> String {
    match (setting.name, setting.kind, setting.default) {
        // There is no other model to go back to.
        ("model", ..) => String::new(),
        (_, Kind::File, _) => "Remove".to_owned(),
        (_, Kind::Switch, "true") => "Back to the default, on".to_owned(),
        (_, Kind::Switch, _) => "Back to the default, off".to_owned(),
        (_, _, "") => "Back to automatic".to_owned(),
        (_, _, default) => format!("Back to the default, {default}"),
    }
}

fn choose(ui: &AppWindow, app: &Shared, row: usize, value: &str) {
    match setting(row).read(value) {
        Ok(value) => save(ui, app, row, Some(value)),
        Err(problem) => complain(ui, app, row, format!("it {problem}")),
    }
}

/// Write one value into the file, or take it out.
fn save(ui: &AppWindow, app: &Shared, row: usize, value: Option<serde_json::Value>) {
    let setting = setting(row);
    let saved = match Options::read() {
        Ok(mut options) => options.save(setting, value).map_err(|mistake| {
            // It may be the other one of two that don't fit together.
            let other = mistake.setting != setting.name;
            let what = if other { options::named(mistake.setting).title } else { "it" };
            format!("{what} {}", mistake.text)
        }),
        // Shown in place of the lines.
        Err(_) => Ok(()),
    };
    match saved {
        Ok(()) => {
            let page = &mut app.borrow_mut().model_page;
            page.problem = None;
            page.typed = None;
            // With another model the other lines change too.
            let changed = if setting.name == "model" { 0..page.rows.row_count() } else { row..row + 1 };
            for row in changed {
                if let Some(mut line) = page.rows.row_data(row) {
                    line.stamp += 1;
                    page.rows.set_row_data(row, line);
                }
            }
        }
        Err(problem) => return complain(ui, app, row, problem),
    }
    show(ui, app);
}

fn complain(ui: &AppWindow, app: &Shared, row: usize, problem: String) {
    app.borrow_mut().model_page.problem = Some((row, format!("Not saved: {problem}.")));
    show(ui, app);
}

/// Save what was written into a field. False when it is wrong.
fn take_typed(ui: &AppWindow, app: &Shared) -> bool {
    let Some((row, text)) = app.borrow_mut().model_page.typed.take() else {
        return true;
    };
    match text.trim() {
        "" => save(ui, app, row, None),
        text => choose(ui, app, row, text),
    }
    app.borrow().model_page.problem.is_none()
}

/// The page is about to disappear. A wrong value keeps it open once, so that nobody thinks it was
/// saved.
pub fn leave(ui: &AppWindow, app: &Shared) -> bool {
    if !take_typed(ui, app) {
        return false;
    }
    app.borrow_mut().model_page.problem = None;
    true
}

fn choose_file(ui: &AppWindow, app: &Shared, row: usize) {
    let answer = dialogs::model_file(ui, app, setting(row).title, move |ui, app, problem| {
        app.borrow_mut().model_page.problem = Some((row, format!("{problem}.")));
        show(ui, app);
    });
    let (weak, app) = (ui.as_weak(), app.clone());
    let _ = slint::spawn_local(async move {
        let file: Option<PathBuf> = answer.await;
        if let (Some(ui), Some(file)) = (weak.upgrade(), file) {
            choose(&ui, &app, row, &file.to_string_lossy());
        }
    });
}

fn open_file(ui: &AppWindow, app: &Shared) {
    let Ok(place) = options::place() else {
        return;
    };
    if !place.exists() {
        return menus::say(ui, app, "There is no file yet. It is made with your first change");
    }
    let program = if cfg!(windows) { "notepad" } else { "xdg-open" };
    if let Err(error) = std::process::Command::new(program).arg(&place).spawn() {
        menus::say(ui, app, &format!("The file could not be opened: {error}"));
    }
}
