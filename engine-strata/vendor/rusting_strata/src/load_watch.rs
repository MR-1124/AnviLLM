//! What a load does now, for a program that shows it. The load runs on one thread, so the watcher belongs to that
//! thread. Without a watcher nothing changes.

use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// NVRTC builds the kernels for this card. It takes minutes, can't tell how far it is, and can't be stopped.
    CardCode,
    /// Layers whose weights are on the card, without their experts.
    Layers { done: usize, total: usize },
    /// Experts that are on the card, of those that get a place there.
    Experts { done: usize, total: usize },
}

/// The watcher answered `false`.
#[derive(Debug)]
pub struct Stopped;

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("loading was stopped") }
}

impl std::error::Error for Stopped {}

type Watcher = Box<dyn Fn(Step) -> bool>;

thread_local! {
    static WATCHER: RefCell<Option<Watcher>> = const { RefCell::new(None) };
}

/// Until this is dropped, the watcher hears of every step of a load on this thread. `false` gives the load up.
pub struct Watching(());

pub fn watch(watcher: impl Fn(Step) -> bool + 'static) -> Watching {
    WATCHER.set(Some(Box::new(watcher)));
    Watching(())
}

impl Drop for Watching {
    fn drop(&mut self) { WATCHER.set(None); }
}

pub(crate) fn at(step: Step) -> anyhow::Result<()> {
    let go_on = WATCHER.with_borrow(|watcher| watcher.as_ref().is_none_or(|watcher| watcher(step)));
    if go_on { Ok(()) } else { Err(Stopped.into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    #[test]
    fn a_watcher_hears_the_steps_and_can_stop_them() {
        assert!(at(Step::CardCode).is_ok(), "nobody watches");
        let watching = watch(|step| step == Step::CardCode);
        assert!(at(Step::CardCode).is_ok());
        let stopped = at(Step::Layers { done: 0, total: 3 }).context("around it").unwrap_err();
        assert!(stopped.is::<Stopped>());
        drop(watching);
        assert!(at(Step::Layers { done: 0, total: 3 }).is_ok());
    }
}
