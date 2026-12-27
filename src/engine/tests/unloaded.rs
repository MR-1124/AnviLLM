//! Taking the model out of the memory while the window stays open.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;

/// Counts how many are in the memory, also when loading is given up.
struct InMemory(Arc<AtomicUsize>);

impl InMemory {
    fn new(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count.clone())
    }
}

impl Drop for InMemory {
    fn drop(&mut self) {
        // Giving many gigabytes back is not done at once.
        std::thread::sleep(Duration::from_millis(50));
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn loaded(count: &Arc<AtomicUsize>) -> Box<dyn Model> {
    let count = count.clone();
    Box::new(Puppet(move |link: Link| {
        let _memory = InMemory::new(&count);
        link.serve(INFO, |job| {
            job.write("Hi");
            Ok(Usage::default())
        });
        Ok(())
    }))
}

#[test]
fn it_says_unloaded_only_when_the_memory_is_free() {
    let count = Arc::new(AtomicUsize::new(0));
    let mut model = Connection::open(loaded(&count));
    wait("loading", || model.info().is_some());
    model.unload();
    assert_eq!(model.state(), State::Unloading);
    assert!(model.is_unloaded() && model.info().is_none());
    wait("unloading", || model.state() == State::Unloaded);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(model.name(), "Puppet", "the window still knows which one it was");
    // Making room reads ahead. Nobody is there to do it, and nothing breaks.
    model.read_ahead(&[Message::user("Hello")], Path::new(""), Effort::High);
    wait("the end of reading ahead", || !model.reads_ahead());
    assert_eq!(model.state(), State::Unloaded);
    assert!(model.close());
}

#[test]
fn a_message_right_after_unloading_waits_for_the_new_one() {
    let count = Arc::new(AtomicUsize::new(0));
    let mut model = Connection::open(loaded(&count));
    wait("loading", || model.info().is_some());
    model.unload();
    // Before the memory is free.
    model.replace(loaded(&count));
    assert_eq!(model.state(), State::Loading(None));
    assert_eq!(ask(&mut model, &[Message::user("Hello")]).text, "Hi");
    assert_eq!(count.load(Ordering::SeqCst), 1, "never two at once");
}

#[test]
fn unloading_ends_the_loading() {
    let count = Arc::new(AtomicUsize::new(0));
    let inside = count.clone();
    let mut model = puppet(move |link| {
        let _memory = InMemory::new(&inside);
        let loading = link.loading();
        while loading(0.5) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    });
    wait("loading", || model.state() == State::Loading(Some(0.5)));
    model.unload();
    wait("unloading", || model.state() == State::Unloaded);
    assert_eq!(count.load(Ordering::SeqCst), 0);
}
