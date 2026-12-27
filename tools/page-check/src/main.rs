//! Tries the hidden browser on this computer: whether it works in the locked room, and which
//! connections it makes. `page-check <folder for the results>`. The browser is loaded into it first.

// Only a part of what these files of the app offer is used here.
#![allow(dead_code, unused_imports)]

use std::path::{Path, PathBuf};

#[path = "../../../src/base64.rs"]
mod base64;
/// The parts of the app, in the same places as there.
#[path = "../../../src/page_check"]
mod page_check {
    pub mod browser;
    pub mod look;
}
#[path = "../../../src/cloud"]
mod cloud {
    pub mod address;
    pub mod http;
    pub mod place {
        pub fn is_here(_: &str) -> bool {
            false
        }
    }
}
#[cfg(windows)]
#[path = "../../../src/windows_job.rs"]
mod windows_job;

#[cfg(windows)]
mod connections;
mod load;
mod outside;
mod pages;
mod probe;
mod ways;

use page_check::look::{self, Browser, Problem, Seen, DRAWING};

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if let [_, first, server, said] = &arguments[..] {
        if first == "--probe" {
            let _ = std::fs::write(said, probe::run(server));
            return;
        }
    }
    let out = PathBuf::from(arguments.get(1).map_or("page-check-results", String::as_str));
    std::fs::create_dir_all(&out).expect("no folder for the results");
    let browser = match look::find::for_tests().map_or_else(|| load::browser(&out), Ok) {
        Ok(browser) => browser,
        Err(problem) => {
            println!("FAIL  no browser: {problem}");
            std::process::exit(1);
        }
    };
    println!("Browser: {}", browser.file_name().unwrap_or_default().to_string_lossy());
    let project = std::env::temp_dir().join(format!("anvillm-page-check-{}", std::process::id()));
    let folder = project.join("project");
    std::fs::create_dir_all(&folder).expect("no temporary folder");
    std::fs::write(project.join("secret.js"), "window.stolen = 1").expect("no temporary folder");

    let holds = probe::check(&folder);
    println!("{}  the lock", if holds { "ok  " } else { "FAIL" });

    let mut works = None;
    for way in &ways::ALL {
        if ways::try_it(way, &browser, &folder, &out) {
            works = Some(way);
            break;
        }
    }

    if let Some(way) = works {
        let more: Vec<&str> = DRAWING.iter().chain(way.more).copied().collect();
        println!("\nWhat a page gets out, {}:", way.name);
        let calls = outside::try_to_call(|text| see(&browser, &folder, text, &more));
        println!("{}  calls: {calls}", if calls == 0 { "ok  " } else { "FAIL" });
        println!("Who draws 3D: {}", renderer(&browser, &folder, &more));
    }
    let _ = std::fs::remove_dir_all(&project);
    println!();
    match works {
        Some(way) if holds => println!("RESULT: it works this way, without connections: {}", way.name),
        _ => println!("RESULT: no locked way works, or the lock doesn't hold"),
    }
}

fn see(browser: &Path, folder: &Path, text: &str, more: &[&str]) -> Result<Seen, Problem> {
    let page = folder.join("page.html");
    std::fs::write(&page, text).expect("the page could not be written");
    let (_running, ends) = Browser::start(browser, more).map_err(Problem::Other)?;
    look::look_in(ends, &page, folder, &std::sync::atomic::AtomicBool::new(false))
}

/// The page tells the name as an error, because errors come back.
fn renderer(browser: &Path, folder: &Path, more: &[&str]) -> String {
    match see(browser, folder, pages::WHO_DRAWS, more) {
        Ok(seen) if seen.no_3d => "no 3D".to_owned(),
        Ok(seen) => seen.errors.join(" "),
        Err(problem) => format!("{problem:?}"),
    }
}
