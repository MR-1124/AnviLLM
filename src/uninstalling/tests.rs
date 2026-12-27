use std::path::{Path, PathBuf};

use super::place::Places;
use super::{chats, found, is_code, models};
use crate::downloads::{self, Download};

const ID: &str = "0194a1b2c3d40001";

struct Pc {
    all: PathBuf,
    places: Places,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.all);
    }
}

fn put(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A computer with everything on it, and files of the user among it.
fn pc(name: &str) -> Pc {
    let all = std::env::temp_dir().join(format!("anvillm-uninstall-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&all);
    let (own, program) = (all.join("AnviLLM"), all.join("program"));
    let places = Places {
        saved: own.join("window-strata"),
        model_settings: program.join("anvillm-model.json"),
        downloads: own.join("downloaded-models.json"),
        model_folders: vec![all.join("home").join(models::FOLDER)],
    };
    let saved = &places.saved;
    put(&saved.join("list.json"), r#"{"version":1,"font":"Inter","new_one":5,"projects":[{"id":"p"}],"chats":[{"id":"c"}]}"#);
    for file in ["chats/ID.json", "pictures/ID.png", "pictures/ID.png.small", "undo/ID.before", "undo/ID.after"] {
        put(&saved.join(file.replace("ID", ID)), "chat");
    }
    put(&saved.join("start-text-strata.bin"), "start");
    put(&saved.join("hidden-browser/159.0/chrome.exe"), "browser");
    put(&saved.join("hidden-browser/159.0/locales/en-US.pak"), "words");
    for file in ["anvillm-model.json", "anvillm-other-models.json", "anvillm-tune.json", "anvillm-gui.exe"] {
        put(&program.join(file), "{}");
    }
    let mine = all.join("Games").join("model.gguf");
    put(&mine, "model");
    put(&mine.with_file_name("model.gguf.0123456789abcdef.part.json"), "notes");
    put(&mine.with_file_name("other.gguf"), "the user's own");
    downloads::add(&places.downloads, Download { file: mine, bytes: 5 }).unwrap();
    Pc { all, places }
}

fn delete(pc: &Pc, words: &[&str]) {
    super::delete(&pc.places, &words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>()).unwrap();
}

fn all_files(folder: &Path) -> Vec<String> {
    fn look(folder: &Path, start: &Path, all: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            match entry.path() {
                path if path.is_dir() => look(&path, start, all),
                path => all.push(path.strip_prefix(start).unwrap().to_string_lossy().replace('\\', "/")),
            }
        }
    }
    let mut all = Vec::new();
    look(folder, folder, &mut all);
    all.sort();
    all
}

#[test]
fn without_a_tick_everything_stays() {
    let pc = pc("nothing");
    let before = all_files(&pc.all);
    delete(&pc, &[]);
    delete(&pc, &["everything", "Chats"]);
    assert_eq!(all_files(&pc.all), before);
}

#[test]
fn everything_leaves_only_what_belongs_to_the_user() {
    let pc = pc("everything");
    put(&pc.places.saved.join("pictures/holiday.png"), "the user's own");
    delete(&pc, &["chats", "settings", "models"]);
    assert_eq!(all_files(&pc.all), ["AnviLLM/window-strata/pictures/holiday.png", "Games/other.gguf", "program/anvillm-gui.exe"]);
    std::fs::remove_file(pc.places.saved.join("pictures/holiday.png")).unwrap();
    delete(&pc, &["chats"]);
    assert!(!pc.all.join("AnviLLM").exists(), "empty folders go too");
}

#[test]
fn chats_and_settings_go_one_without_the_other() {
    let list = |pc: &Pc| std::fs::read_to_string(pc.places.saved.join("list.json")).unwrap();
    let one = pc("chats");
    delete(&one, &["chats"]);
    assert_eq!(list(&one), r#"{"font":"Inter","new_one":5,"version":1}"#);
    assert_eq!((chats::count(&one.places), one.places.model_settings.exists()), (0, true));
    assert!(one.places.saved.join("hidden-browser/159.0/chrome.exe").exists());

    let other = pc("settings");
    delete(&other, &["settings"]);
    assert_eq!(list(&other), r#"{"chats":[{"id":"c"}],"projects":[{"id":"p"}],"version":1}"#);
    assert_eq!((chats::count(&other.places), other.places.model_settings.exists()), (1, false));
    assert!(other.all.join("Games/model.gguf").exists() && !other.places.saved.join("hidden-browser").exists());
}

#[test]
fn a_list_that_cant_be_read_is_told_and_stays() {
    let pc = pc("broken");
    put(&pc.places.saved.join("list.json"), "{");
    let told = super::delete(&pc.places, &["settings".to_owned()]).unwrap_err();
    assert!(told.contains("list.json") && pc.places.saved.join("list.json").exists());
}

#[test]
fn only_models_that_auto_tune_loaded() {
    let pc = pc("models");
    let folder = &pc.places.model_folders[0];
    let name = "Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf";
    // The name is in the list, but not with this size.
    put(&folder.join(name), "the user's own");
    put(&folder.join("mine.gguf"), "the user's own");
    let part = folder.join(format!("{name}.0123456789abcdef.part"));
    put(&part, "half");
    let mut files = models::files(&pc.places);
    files.sort();
    let games = pc.all.join("Games");
    let mut wanted = vec![games.join("model.gguf"), games.join("model.gguf.0123456789abcdef.part.json"), part.clone()];
    wanted.sort();
    assert_eq!(files, wanted);

    // The real size, without its bytes on the drive.
    let whole = std::fs::File::create(folder.join(name)).unwrap();
    whole.set_len(15_537_914_144).unwrap();
    assert!(found::all(&pc.places).iter().any(|(name, text)| *name == "MODELSFOUND" && text.starts_with("15.5 GB, in ")));
    delete(&pc, &["models"]);
    assert!(!folder.join(name).exists() && !part.exists() && folder.join("mine.gguf").exists());
    assert!(!pc.places.downloads.exists() && games.join("other.gguf").exists());
}

#[test]
fn the_page_only_hears_of_what_is_there() {
    let pc = pc("page");
    let names = |pc: &Pc| found::all(&pc.places).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(&pc), ["REMOVE", "UNINSTALLER", "CHATSFOUND", "SETTINGSFOUND", "MODELSFOUND"]);
    assert!(found::all(&pc.places)[2].1.starts_with("1 chat, 1 KB, in "));
    assert!(found::all(&pc.places)[3].1.starts_with("1 KB with the hidden browser, in "));
    delete(&pc, &["chats", "settings", "models"]);
    assert_eq!(names(&pc), ["REMOVE", "UNINSTALLER"]);
    assert!(is_code("{7B0E6C52-3C1D-4E0B-9C5A-52A1D0F4E8B7}") && !is_code("{7B0E6C52} /x something else"));
}
