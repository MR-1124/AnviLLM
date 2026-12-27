//! Added by AnviLLM: which work is recorded as a CUDA graph. A graph takes the launches of a step off the processor,
//! but each one holds host memory, so `STRATA_GRAPH_FOR` names the shapes that are worth it: a list of `main<n>` (the
//! model's forward of n tokens), `guess<n>` (the draft head's) and `back` (the rollback). Unset: all, as before.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static WANTED: LazyLock<Option<Vec<String>>> =
    LazyLock::new(|| std::env::var("STRATA_GRAPH_FOR").ok().map(|list| list.split(',').map(|name| name.trim().to_owned()).collect()));

pub fn wanted(what: &str, tokens: usize) -> bool {
    WANTED.as_ref().is_none_or(|list| list.iter().any(|name| name.strip_prefix(what).is_some_and(|n| n.is_empty() || n.parse() == Ok(tokens))))
}

/// The recording of the model's forward that `key` replaces, with a chosen list. A text that grows past a limit gets
/// another recording and never goes back to the old one, which would keep 13 MiB of RAM.
pub fn outdated(key: u64) -> Option<u64> {
    static LAST: AtomicU64 = AtomicU64::new(0);
    WANTED.as_ref()?;
    let old = LAST.swap(key, Relaxed);
    (old != 0 && old != key).then_some(old)
}
