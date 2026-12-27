//! On Linux: NVIDIA's compiler for graphics card code that came with the program. The finished code beside it was made
//! with this one, and another one from the system would not take it (`card_code.rs`). On Windows the DLL beside the
//! program comes first anyway.
//!
//! It is the last one of CUDA 12: its code runs with drivers from 525 on, that of CUDA 13 only from 580, and Debian 13 has
//! 550. It is also the last one for GTX 10 cards.

use std::path::Path;

const FILE: &str = "libnvrtc.so.12";

/// `STRATA_NVRTC` from the user wins.
pub(crate) fn use_it(folder: &Path) {
    let file = folder.join(FILE);
    if cfg!(target_os = "linux") && std::env::var_os("STRATA_NVRTC").is_none() && file.is_file() {
        std::env::set_var("STRATA_NVRTC", file);
    }
}
