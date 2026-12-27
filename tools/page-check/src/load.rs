//! Loads the browser as the app does.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::page_check::browser::{self, Kept};

pub fn browser(out: &Path) -> Result<PathBuf, String> {
    let (folder, source) = (out.join("browser"), browser::ours());
    let started = Instant::now();
    if !matches!(browser::kept(&folder, &source), Kept::Ready(_)) {
        println!("Loading {} MB from {}", source.bytes / 1_000_000, source.address);
        let mut last = None;
        browser::get(&folder, &source, &mut |doing, bytes| {
            let now = (doing, bytes * 10 / source.bytes);
            if last != Some(now) {
                println!("  {doing:?} {} %", now.1 * 10);
                last = Some(now);
            }
            true
        })?;
        println!("ok    loaded, checked and unpacked in {} s", started.elapsed().as_secs());
    }
    match browser::kept(&folder, &source) {
        Kept::Ready(program) => std::path::absolute(program).map_err(|error| error.to_string()),
        other => Err(format!("{other:?}")),
    }
}
