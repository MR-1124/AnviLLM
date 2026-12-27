//! The first start on a computer, when the code for the graphics card is built.

use std::sync::mpsc::channel;

use super::{puppet, wait};

#[test]
fn says_that_the_code_for_the_card_is_built() {
    let (go, wait_for_go) = channel::<()>();
    let model = puppet(move |link| {
        let building = link.building();
        building(true);
        wait_for_go.recv().unwrap();
        building(false);
        wait_for_go.recv().unwrap();
        Ok(())
    });
    wait("building", || model.building());
    go.send(()).unwrap();
    wait("built", || !model.building());
    go.send(()).unwrap();
}
