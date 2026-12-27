//! The ways to start the browser that are compared, each with the same few pages.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::page_check::look::{self, Browser, Problem, Seen, DRAWING};
use crate::pages;

pub struct Way {
    pub name: &'static str,
    pub locked: bool,
    pub more: &'static [&'static str],
}

/// The browser's own part for 3D, in place of the one of Windows. The last word counts.
const OWN_3D: &str = "--use-angle=swiftshader";
const ALLOWED: &str = "--enable-unsafe-swiftshader";

pub const ALL: [Way; 2] = [
    Way { name: "locked", locked: true, more: &[] },
    Way { name: "locked, its own part for 3D", locked: true, more: &[OWN_3D, ALLOWED] },
];

/// The browser's own connections may come a while after the start.
const OPEN: Duration = Duration::from_secs(15);

/// Whether the pages work and nothing got out.
pub fn try_it(way: &Way, browser: &Path, folder: &Path, out: &Path) -> bool {
    println!("\n== {} ==", way.name);
    let (mut good, mut calls) = (true, 0);
    for (at, page) in pages::ALL.iter().enumerate() {
        let started = Instant::now();
        let (seen, talked) = open(way, browser, folder, page.text, Duration::ZERO);
        let problem = (page.check)(&seen);
        println!("{}  {:<14} {:>5.1} s  {}", if problem.is_some() { "FAIL" } else { "ok  " }, page.name, started.elapsed().as_secs_f32(), problem.as_deref().unwrap_or(""));
        match &seen {
            Err(problem) => println!("        {problem:?}"),
            Ok(seen) => seen.errors.iter().for_each(|error| println!("        {error}")),
        }
        if let Ok(Seen { picture: Some(picture), .. }) = &seen {
            let name: String = way.name.chars().filter(|letter| letter.is_ascii_alphabetic()).collect();
            let _ = std::fs::write(out.join(format!("{name}-{}.png", page.name)), picture);
        }
        talked.iter().for_each(|call| println!("        CONNECTION {call}"));
        calls += talked.len();
        good &= problem.is_none();
        if at == 0 && seen.is_err() {
            println!("      The other pages are left out, because the browser doesn't work this way.");
            return false;
        }
    }
    let (seen, talked) = open(way, browser, folder, pages::ALL[0].text, OPEN);
    println!("{}  open for {} s", if seen.is_ok() { "ok  " } else { "FAIL" }, OPEN.as_secs());
    talked.iter().for_each(|call| println!("        CONNECTION {call}"));
    calls += talked.len();
    println!("connections to other computers: {calls}");
    good && seen.is_ok() && calls == 0
}

fn open(way: &Way, browser: &Path, folder: &Path, text: &str, after: Duration) -> (Result<Seen, Problem>, Vec<String>) {
    let page = folder.join("page.html");
    std::fs::write(&page, text).expect("the page could not be written");
    let more: Vec<&str> = DRAWING.iter().chain(way.more).copied().chain(["--enable-logging"]).collect();
    let (running, ends) = match Browser::start_in(browser, &more, way.locked) {
        Err(problem) => return (Err(Problem::Other(problem)), Vec::new()),
        Ok(started) => started,
    };
    let end = AtomicBool::new(false);
    std::thread::scope(|scope| {
        #[cfg(windows)]
        let watcher = {
            let (job, end) = (&running.job, &end);
            scope.spawn(move || crate::connections::watch(job, end))
        };
        #[cfg(not(windows))]
        let watcher = scope.spawn(std::collections::BTreeSet::new);
        // Its pipes close with the session, and then the browser would end by itself.
        let kept = (ends.to_browser.try_clone(), ends.from_browser.try_clone());
        let seen = look::look_in(ends, &page, folder, &AtomicBool::new(false));
        std::thread::sleep(after);
        drop(kept);
        end.store(true, Ordering::Relaxed);
        let talked = watcher.join().unwrap_or_default().into_iter().collect();
        if seen.is_err() {
            #[cfg(windows)]
            if let Some(code) = running.program.as_ref().and_then(|program| program.ended_with()) {
                println!("        the browser ended by itself with {code:#x}");
            }
            #[cfg(windows)]
            tell_log(&running.profile.join(look::ERRORS));
            tell_log(&running.profile.join("chrome_debug.log"));
        }
        (seen, talked)
    })
}

/// The last words of the browser, without the user's name.
fn tell_log(file: &Path) {
    let Ok(log) = std::fs::read(file) else { return };
    let user = std::env::var("USERNAME").unwrap_or_default();
    let log = String::from_utf8_lossy(&log).into_owned();
    let lines: Vec<_> = log.lines().collect();
    for line in &lines[lines.len().saturating_sub(12)..] {
        let line = if user.is_empty() { (*line).to_owned() } else { line.replace(&user, "USER") };
        println!("        log: {}", line.chars().take(300).collect::<String>());
    }
}
