//! No model on this computer: the memory is free, and the window stays open. Something small holds
//! the place of the model, so that its name is still known. The connection lets the model before it
//! end first, so when this one says that it is unloaded, the memory has really been given back.

use super::{Connection, State};
use crate::engine::{Link, Model};

struct Nothing {
    name: String,
    simulated: bool,
}

impl Model for Nothing {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn simulated(&self) -> bool {
        self.simulated
    }

    fn at_first(&self) -> State {
        State::Unloading
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        link.shared.set(State::Unloaded);
        // Nobody answers here. Until another model comes, or the window closes.
        while link.jobs.recv().is_ok() {}
        Ok(())
    }
}

impl Connection {
    /// Let the model go. To load one again, [`Self::replace`] this.
    pub fn unload(&mut self) {
        let nothing = Nothing { name: self.name.clone(), simulated: self.simulated };
        self.replace(Box::new(nothing));
    }

    /// Unloaded, or about to be.
    pub fn is_unloaded(&self) -> bool {
        matches!(self.state(), State::Unloading | State::Unloaded)
    }
}
