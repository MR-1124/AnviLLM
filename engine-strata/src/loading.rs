//! What loading the model does now, so that a window can show it, and stop it.

use rusting_strata::load_watch::{self, Stopped, Watching};
/// `CardCode`: the code for this graphics card is built, only once and for minutes.
pub use rusting_strata::load_watch::Step;

/// Tells `watch` about every step, until the answer is dropped. `false` gives the loading up, at the
/// next step: the building of the card's code itself can't be stopped.
pub(crate) fn tell(watch: impl Fn(Step) -> bool + 'static) -> Watching {
    load_watch::watch(watch)
}

/// Whether loading ended because the watcher said so, and not with a problem.
pub fn was_stopped(problem: &anyhow::Error) -> bool {
    problem.is::<Stopped>()
}
