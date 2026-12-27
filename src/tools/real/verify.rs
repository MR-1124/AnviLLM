//! `verify_file`: finds mistakes in how a file is written. It never runs the file.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::page::{self, Page};
use super::{place, process, text};
use crate::tools::Call;

const MOST_TIME: Duration = Duration::from_secs(20);
/// Reads the program's text without running it.
const PYTHON: &str = "import ast, sys; ast.parse(open(sys.argv[1], encoding='utf-8-sig').read(), sys.argv[2])";

pub fn verify(call: &Call, folder: &Path, cancel: &AtomicBool) -> Result<String, String> {
    let place = place::existing(folder, call.get("path").unwrap_or_default())?;
    let file = text::load(&place.path, &place.name)?;
    let ending = place.name.rsplit('.').next().unwrap_or_default().to_lowercase();
    let checker = Checker { name: &place.name, folder, cancel };
    match ending.as_str() {
        "json" => match serde_json::from_str::<serde_json::Value>(&file.text) {
            Ok(_) => Ok("No errors found.".to_owned()),
            Err(error) => Err(format!("{}: {error}", place.name)),
        },
        "js" | "mjs" | "cjs" => checker.check(&file.text, &ending),
        "py" => checker.check(&file.text, "py"),
        "html" | "htm" => {
            let page = Page::read(&file.text, &place.name)?;
            for script in &page.scripts {
                checker.check(&script.text, script.ending).map_err(page::explain)?;
            }
            Ok(page.summary())
        }
        _ => Err("Only .html, .js, .py and .json files can be checked.".to_owned()),
    }
}

struct Checker<'a> {
    name: &'a str,
    folder: &'a Path,
    cancel: &'a AtomicBool,
}

impl Checker<'_> {
    /// Checks a copy outside the project, so no settings in the project have a say.
    fn check(&self, text: &str, ending: &str) -> Result<String, String> {
        let place = std::env::temp_dir().join(format!("anvillm-check-{}", crate::storage::new_id()));
        let copy = place.join(format!("copy.{ending}"));
        let result = std::fs::create_dir(&place)
            .and_then(|()| std::fs::write(&copy, text))
            .map_err(|error| error.to_string())
            .and_then(|()| self.run(&copy, &place, ending));
        let _ = std::fs::remove_file(&copy);
        let _ = std::fs::remove_dir(&place);
        result
    }

    fn run(&self, copy: &Path, place: &Path, ending: &str) -> Result<String, String> {
        let path = copy.to_string_lossy().into_owned();
        let (programs, arguments): (&[&str], _) = match ending {
            "py" => {
                let words = ["-I", "-c", PYTHON, &path, self.name];
                (&["python", "python3"], words.map(str::to_owned).to_vec())
            }
            _ => (&["node"], vec!["--check".to_owned(), path.clone()]),
        };
        let found = programs.iter().find_map(|program| process::find(program, self.folder).ok());
        let program = found.ok_or_else(|| format!("{} is not installed, so this can't be checked.", programs[0]))?;
        let finished = process::run(&program, &arguments, place, MOST_TIME, self.cancel)?;
        match finished.code {
            Some(0) => Ok("No errors found.".to_owned()),
            _ if finished.too_slow => Err("The check took too long.".to_owned()),
            _ => Err(finished.output.replace(&path, self.name)),
        }
    }
}
