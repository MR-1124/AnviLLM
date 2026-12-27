//! The key of a service. Windows keeps it in its own store for passwords (Credential Manager), Linux in the desktop's
//! keyring, tied to the address it belongs to. AnviLLM never writes it to a file, a chat or an error.

use super::address::Address;

#[cfg(not(windows))]
mod keyring;
#[cfg(not(windows))]
#[path = "key/linux.rs"]
mod store;

/// Windows takes no longer ones.
const LONGEST: usize = 2_000;

/// Has no `Debug` on purpose, so that it can't end up in a message.
#[derive(Clone, PartialEq)]
pub struct Key(String);

impl Key {
    /// What was typed or pasted. Anything but plain letters and signs can't be part of a key.
    pub fn read(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let fits = !text.is_empty() && text.len() <= LONGEST && text.bytes().all(|letter| letter.is_ascii_graphic());
        fits.then(|| Self(text.to_owned())).ok_or_else(|| "This does not look like a key".to_owned())
    }

    /// For the header, and nothing else.
    pub fn header(&self) -> String {
        format!("Bearer {}", self.0)
    }

    /// A service may repeat the key in its answer. That is never shown.
    pub fn take_out_of(&self, text: &str) -> String {
        text.replace(&self.0, "[key]")
    }
}

/// What to do when a service has none.
pub const MISSING: &str = if cfg!(windows) {
    "Type it again in the settings, Other models, Edit"
} else {
    "If your keyring is locked, unlock it and choose the model again. Or type the key again in the settings, Other models, Edit"
};

/// The name in the store.
fn name(address: &Address) -> String {
    format!("AnviLLM/{}", address.origin())
}

pub use store::{forget, forget_all, has, keeper, load, save};

#[cfg(windows)]
mod store {
    use std::ptr::null_mut;

    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredEnumerateW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    use super::{name, Address, Key};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// What the form says about it.
    pub fn keeper() -> Option<&'static str> {
        Some("Windows")
    }

    pub fn has(address: &Address) -> bool {
        load(address).is_some()
    }

    pub fn save(address: &Address, key: &Key) -> Result<(), String> {
        let (mut target, mut user, mut bytes) = (wide(&name(address)), wide("AnviLLM"), key.0.clone().into_bytes());
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: user.as_mut_ptr(),
            ..CREDENTIALW::default()
        };
        // SAFETY: everything the credential points to lives until the call is done.
        let saved = unsafe { CredWriteW(&credential, 0) } != 0;
        let problem = || format!("Windows did not save the key: {}", std::io::Error::last_os_error());
        saved.then_some(()).ok_or_else(problem)
    }

    pub fn load(address: &Address) -> Option<Key> {
        let target = wide(&name(address));
        let mut found: *mut CREDENTIALW = null_mut();
        // SAFETY: Windows fills in `found` when it says so, and gets it back afterwards.
        unsafe {
            if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
                return None;
            }
            let (start, length) = ((*found).CredentialBlob, (*found).CredentialBlobSize as usize);
            let bytes = if start.is_null() { Vec::new() } else { std::slice::from_raw_parts(start, length).to_vec() };
            CredFree(found.cast());
            Key::read(std::str::from_utf8(&bytes).ok()?).ok()
        }
    }

    pub fn forget(address: &Address) {
        let target = wide(&name(address));
        // SAFETY: the name ends with a zero. If there is no such key, nothing happens.
        unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
    }

    /// Every key that AnviLLM has saved, also of a service that is no longer in its list.
    pub fn forget_all() {
        let ours = wide("AnviLLM/*");
        let (mut count, mut all) = (0, null_mut());
        // SAFETY: Windows fills in both when it says so. The names live until the list goes back.
        unsafe {
            if CredEnumerateW(ours.as_ptr(), 0, &mut count, &mut all) == 0 {
                return;
            }
            for &credential in std::slice::from_raw_parts(all, count as usize) {
                CredDeleteW((*credential).TargetName, CRED_TYPE_GENERIC, 0);
            }
            CredFree(all.cast());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_belongs_to_one_address() {
        let place = |port| Address::read(&format!("http://127.0.0.1:{port}/v1")).unwrap();
        let (mine, other) = (place(4001), place(4002));
        let key = Key::read(" abc-123\n").unwrap();
        save(&mine, &key).unwrap();
        assert!(load(&mine) == Some(key.clone()) && load(&other).is_none());
        assert_eq!(key.take_out_of("Wrong key abc-123!"), "Wrong key [key]!");
        forget(&mine);
        assert!(load(&mine).is_none());
    }

    #[test]
    fn a_key_can_not_smuggle_in_a_header() {
        assert!(Key::read("abc\r\nX-Other: 1").is_err());
        assert!(Key::read("  ").is_err() && Key::read("nyckel å").is_err());
    }
}
