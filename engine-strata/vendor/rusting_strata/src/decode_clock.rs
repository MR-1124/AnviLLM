//! Added by AnviLLM: how long each part of a decode step takes, for `engine-strata/examples/speed.rs`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[derive(Clone, Copy)]
pub enum Part { Guess, Launch, Wait, Pick, Count, Swap, Back }

const NAMES: [&str; 7] = ["guess", "launch", "wait", "pick", "count", "swap", "back"];
static SPENT: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

/// Adds the time since `begin` to `part`, and returns now.
pub fn add(part: Part, begin: Instant) -> Instant {
    let now = Instant::now();
    SPENT[part as usize].fetch_add((now - begin).as_nanos() as u64, Ordering::Relaxed);
    now
}

/// The seconds of every part since the last call.
pub fn take() -> [(&'static str, f64); 7] {
    std::array::from_fn(|i| (NAMES[i], SPENT[i].swap(0, Ordering::Relaxed) as f64 / 1e9))
}
