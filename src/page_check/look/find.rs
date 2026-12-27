//! Which browser is used: the one that the user has loaded for it (`browser/`).

use std::path::PathBuf;

/// Another browser of the same family, for tests.
const OVERRIDE: &str = "ANVILLM_BROWSER";

pub fn for_tests() -> Option<PathBuf> {
    std::env::var_os(OVERRIDE).map(PathBuf::from).filter(|place| place.is_file())
}
