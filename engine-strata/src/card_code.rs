//! The code for the graphics card. RustingStrata builds it at the first start on a computer, which takes 4 to 6
//! minutes on one processor core. A package brings it for common cards, beside the program; other cards and other
//! types of K/V build their own as before. GTX 10 cards can't, so they need the finished code. `examples/card_code.rs` makes the files.

use std::path::{Path, PathBuf};

use anyhow::Result;
use rusting_strata::cuda::shipped;

use crate::{nvrtc_beside, Config};

/// Lets RustingStrata look for finished code beside the program.
pub(crate) fn look_beside_program() {
    let folder = std::env::current_exe().ok().and_then(|program| program.parent().map(Path::to_owned));
    match folder {
        Some(folder) => {
            nvrtc_beside::use_it(&folder);
            std::env::set_var("STRATA_CUBIN_SHIPPED", folder);
        }
        None => std::env::remove_var("STRATA_CUBIN_SHIPPED"),
    }
}

/// One card of each kind that has code of its own.
pub fn cards() -> impl Iterator<Item = &'static str> {
    shipped::CARDS.iter().map(|card| card.0)
}

/// Whether its code can only be made with the NVRTC of CUDA 12.
pub fn needs_nvrtc_12(card: &str) -> bool {
    shipped::needs_nvrtc_12(card)
}

/// Builds the code for one of [`cards`] with the usual settings, without needing the card.
pub fn build(card: &str, folder: &Path) -> Result<PathBuf> {
    let usual = Config::default();
    shipped::build(card, &usual.cache_type_k, &usual.cache_type_v, folder)
}
