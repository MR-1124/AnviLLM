//! Where a key is kept on Linux: in the desktop's keyring. Without one it is gone when the window closes, and it never
//! lies in a file.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use super::keyring::{Keyring, Trouble};
use super::{name, Address, Key};

/// Only for this run of the program.
static HERE: LazyLock<Mutex<HashMap<String, Key>>> = LazyLock::new(Mutex::default);
/// The keyring is there, but did not take a key.
static REFUSED: AtomicBool = AtomicBool::new(false);

fn here() -> MutexGuard<'static, HashMap<String, Key>> {
    HERE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tests must never touch the user's own.
fn keyring() -> Option<Keyring> {
    if cfg!(test) || REFUSED.load(Ordering::Relaxed) { None } else { Keyring::open() }
}

/// What the form says about it, or `None` when a key is lost with the window.
pub fn keeper() -> Option<&'static str> {
    keyring().map(|_| "the keyring")
}

pub fn save(address: &Address, key: &Key) -> Result<(), String> {
    if let Some(keyring) = keyring() {
        return match keyring.save(address, key) {
            Ok(()) => {
                here().remove(&name(address));
                Ok(())
            }
            Err(trouble) => {
                REFUSED.store(true, Ordering::Relaxed);
                let why = if matches!(trouble, Trouble::Locked) { "is locked" } else { "did not save the key" };
                Err(format!("The keyring {why}. Press Save again to keep the key only until AnviLLM closes"))
            }
        };
    }
    here().insert(name(address), key.clone());
    Ok(())
}

/// May ask the user to unlock the keyring, and waits for that.
pub fn load(address: &Address) -> Option<Key> {
    let kept = here().get(&name(address)).cloned();
    kept.or_else(|| Keyring::load(&keyring()?, address).ok()?)
}

/// Never asks the user anything.
pub fn has(address: &Address) -> bool {
    here().contains_key(&name(address)) || keyring().is_some_and(|keyring| keyring.has(address))
}

pub fn forget(address: &Address) {
    here().remove(&name(address));
    if let Some(keyring) = keyring() {
        let _ = keyring.forget(address);
    }
}

/// Every key that AnviLLM has saved, also of a service that is no longer in its list.
pub fn forget_all() {
    here().clear();
    if let Some(keyring) = keyring() {
        let _ = keyring.forget_all();
    }
}
