//! The list of models in the window for a cloud model: what the service has, and whether the one
//! that was written is among them.

use std::sync::{Arc, Mutex};

use slint::{ComponentHandle, ModelRc, VecModel};

use super::models;
use super::service::Service;
use super::settings::{key_for, say, written};
use crate::app::Shared;
use crate::{AppWindow, CloudSettings, FoundModel};

/// Lines of the list of models.
const MOST_FOUND: usize = 60;

/// What the form knows besides its fields.
#[derive(Default)]
pub struct Form {
    /// The model whose settings these are, or `None` for a new one.
    pub at: Option<usize>,
    /// What the service has named.
    pub models: Vec<Service>,
    /// Those of them on screen.
    fitting: Vec<usize>,
    answer: Answer,
    /// The model is saved when the answer has it.
    saving: bool,
    /// The service gave no list, and the user knows that.
    unchecked: bool,
}

impl Form {
    pub fn new(at: Option<usize>) -> Self {
        Self { at, ..Self::default() }
    }
}

/// Where the thread that asks leaves the answer. Every question has its own, so a late answer to
/// an earlier one is never seen.
type Answer = Arc<Mutex<Option<Result<Vec<Service>, String>>>>;

/// Ask on a thread of its own, so the window never waits. `saving` goes on with that afterwards.
pub fn find(ui: &AppWindow, app: &Shared, saving: bool) {
    let service = written(ui);
    let asked = service.place().and_then(|address| {
        let key = key_for(ui, &address)?;
        if key.is_none() && !address.is_here() {
            return Err("Enter your API key first".to_owned());
        }
        Ok(key)
    });
    let key = match asked {
        Ok(key) => key,
        Err(problem) => return say(ui, &problem),
    };
    let answer = Answer::default();
    match &mut app.borrow_mut().cloud.form {
        Some(form) => (form.answer, form.saving) = (answer.clone(), saving),
        None => return,
    }
    ui.global::<CloudSettings>().set_asking(true);
    say(ui, if saving { "Checking if the service has this model" } else { "" });
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let found = models::find(&service, key.as_ref());
        *answer.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(found);
        let _ = weak.upgrade_in_event_loop(|ui| ui.global::<CloudSettings>().invoke_found_ready());
    });
}

/// An answer has arrived. True when the model can be saved now.
pub fn found(ui: &AppWindow, app: &Shared) -> bool {
    let (answer, saving) = {
        let app = app.borrow();
        let Some(form) = &app.cloud.form else {
            return false;
        };
        let answer = form.answer.lock().unwrap_or_else(|broken| broken.into_inner()).take();
        (answer, form.saving)
    };
    let Some(answer) = answer else {
        return false;
    };
    ui.global::<CloudSettings>().set_asking(false);
    let listed = answer.is_ok();
    match &answer {
        Ok(models) => say(ui, &format!("{} models", models.len())),
        // Not every service has a list.
        Err(problem) if saving => say(ui, &format!("{problem}. To use the model anyway, press the button again")),
        Err(problem) => say(ui, problem),
    }
    if let Some(form) = &mut app.borrow_mut().cloud.form {
        form.unchecked = saving && !listed;
        form.models = answer.unwrap_or_default();
    }
    list(ui, app);
    saving && listed
}

/// Whether the service has the model that was written.
pub enum Checked {
    /// Its id, as the service writes it.
    Good(String),
    /// Only the service can tell.
    Ask,
    Unknown,
}

pub fn check(app: &Shared, service: &Service) -> Checked {
    let app = app.borrow();
    let good = || Checked::Good(service.model.clone());
    let Some(form) = &app.cloud.form else {
        return good();
    };
    let before = form.at.and_then(|at| app.cloud.services.get(at));
    let same = before.is_some_and(|before| before.address == service.address && before.model == service.model);
    // A server on this computer mostly has one model and takes any name for it.
    if (same || form.unchecked) && form.models.is_empty() || service.place().is_ok_and(|address| address.is_here()) {
        return good();
    }
    in_list(&form.models, &service.model)
}

fn in_list(models: &[Service], id: &str) -> Checked {
    match models.iter().find(|model| model.model.eq_ignore_ascii_case(id)) {
        Some(model) => Checked::Good(model.model.clone()),
        None if models.is_empty() => Checked::Ask,
        None => Checked::Unknown,
    }
}

/// Show the models that fit what is written.
pub fn list(ui: &AppWindow, app: &Shared) {
    let form = ui.global::<CloudSettings>();
    let wanted = form.get_model().trim().to_lowercase();
    let mut app = app.borrow_mut();
    let Some(known) = &mut app.cloud.form else {
        return;
    };
    known.fitting = fitting(&known.models, &wanted);
    let rows = known.fitting.iter().map(|&at| &known.models[at]);
    let rows: Vec<_> = rows.map(|model| FoundModel { name: model.name.as_str().into(), id: model.model.as_str().into() }).collect();
    form.set_found(ModelRc::new(VecModel::from(rows)));
}

/// Those that have every word. All of them when one was already picked, or when none fits.
fn fitting(models: &[Service], wanted: &str) -> Vec<usize> {
    let picked = models.iter().any(|model| model.model.to_lowercase() == wanted);
    let fits = |model: &Service| {
        let text = format!("{} {}", model.model, model.name).to_lowercase();
        picked || wanted.split_whitespace().all(|word| text.contains(word))
    };
    let mut fitting: Vec<usize> = (0..models.len()).filter(|&at| fits(&models[at])).collect();
    if fitting.is_empty() {
        fitting = (0..models.len()).collect();
    }
    fitting.sort_by_key(|&at| models[at].model.to_lowercase() != wanted);
    fitting.truncate(MOST_FOUND);
    fitting
}

pub fn pick(ui: &AppWindow, app: &Shared, row: usize) {
    let model = {
        let app = app.borrow();
        app.cloud.form.as_ref().and_then(|form| form.models.get(*form.fitting.get(row)?).cloned())
    };
    if let Some(model) = model {
        let form = ui.global::<CloudSettings>();
        form.set_model(model.model.as_str().into());
        form.set_pictures(model.pictures);
        list(ui, app);
    }
}

#[cfg(test)]
mod tests {
    use super::super::service::COMMAND_CODE;
    use super::*;

    #[test]
    fn the_list_follows_what_is_written() {
        let models = ["deepseek/deepseek-v4.1-flash", "glm-5-2", "deepseek/deepseek-v4-flash"];
        let models = models.map(|model| Service::new(COMMAND_CODE, model));
        assert_eq!(fitting(&models, ""), [0, 1, 2]);
        assert_eq!(fitting(&models, "flash 4.1"), [0]);
        assert_eq!(fitting(&models, "glm-5-2"), [1, 0, 2], "the picked one is first, and the others stay");
        assert_eq!(fitting(&models, "commandcode"), [0, 1, 2], "no fit is no reason for an empty list");
    }

    #[test]
    fn the_name_of_the_service_is_no_model() {
        let models = [Service::new(COMMAND_CODE, "deepseek/deepseek-v4.1-flash")];
        assert!(matches!(in_list(&models, "commandcode"), Checked::Unknown));
        assert!(matches!(in_list(&[], "commandcode"), Checked::Ask));
        assert!(matches!(in_list(&models, "DeepSeek/DeepSeek-V4.1-Flash"), Checked::Good(id) if id == models[0].model));
    }
}
