//! Kernels that were built before, on another computer, and lie in a folder that came with the program: the first
//! start then has nothing to build. `STRATA_CUBIN_SHIPPED` names the folder. The file name holds the same key as the
//! cache, so a file for other kernels, another NVRTC or another card is never found, and the kernels are built here.
//!
//! NVRTC 13 can't build for GTX 10 (Pascal) any more, 12.x can. Their file is made with 12.x, and its key only says
//! that, so a program that carries NVRTC 13 finds it.

use std::path::{Path, PathBuf};

use super::{arch_support_error, cache_key, card_source, nvrtc, nvrtc_tag, parse_kv_mode};

/// NVIDIA cards by what they need: an example of their name, their architecture, and the number that CUDA gives it.
/// GTX 16 and RTX 20 share an architecture, but not the kernels (`turing_fma`).
pub const CARDS: [(&str, &str, (i32, i32)); 6] = [
    ("GTX 1060", "sm_61", (6, 1)),
    ("GTX 1660", "sm_75", (7, 5)),
    ("RTX 2060", "sm_75", (7, 5)),
    ("RTX 3060", "sm_86", (8, 6)),
    ("RTX 4060", "sm_89", (8, 9)),
    ("RTX 5060", "sm_120", (12, 0)),
];

/// Whether only an NVRTC 12.x builds for it.
pub fn needs_nvrtc_12(card: &str) -> bool {
    CARDS.iter().any(|one| one.0 == card && dropped(one.2))
}

fn dropped(cc: (i32, i32)) -> bool {
    arch_support_error(cc, (13, 0)).is_some()
}

/// The NVRTC part of a file's key. `loaded` is that of the NVRTC here.
fn tag(cc: (i32, i32), loaded: &str) -> String {
    if dropped(cc) { nvrtc_tag(Some((12, 0)), &nvrtc::extra_opts()) } else { loaded.to_string() }
}

fn name(src: &str, arch: &str, tag: &str) -> String {
    format!("card-{arch}-{:016x}.cubin", cache_key(src, arch, tag))
}

/// The kernels from the folder, if it has exactly these.
pub(super) fn read(src: &str, arch: &str, cc: (i32, i32), loaded: &str) -> Option<Vec<u8>> {
    let folder = std::env::var_os("STRATA_CUBIN_SHIPPED").filter(|folder| !folder.is_empty())?;
    std::fs::read(Path::new(&folder).join(name(src, arch, &tag(cc, loaded)))).ok()
}

/// Builds the kernels for one of [`CARDS`] into `folder`, with these types of K/V. It needs no graphics card. A file
/// that is there already stays.
pub fn build(card: &str, kv_k: &str, kv_v: &str, folder: &Path) -> anyhow::Result<PathBuf> {
    let &(card, arch, cc) = CARDS.iter().find(|one| one.0 == card)
        .ok_or_else(|| anyhow::anyhow!("{card} is not one of the cards"))?;
    let src = card_source(card, cc, parse_kv_mode(kv_k), parse_kv_mode(kv_v));
    let version = nvrtc::version().ok_or_else(nvrtc::missing)?;
    if let Some(why) = arch_support_error(cc, version) { anyhow::bail!(why); }
    // Its key doesn't tell 12.x from an older one.
    anyhow::ensure!(!dropped(cc) || version.0 == 12, "{card} needs NVRTC 12.x, this one is {}.{}", version.0, version.1);
    let file = folder.join(name(&src, arch, &tag(cc, &nvrtc_tag(Some(version), &nvrtc::extra_opts()))));
    if !file.is_file() {
        // Whole or not at all, also when it is stopped.
        let half = file.with_extension("half");
        std::fs::write(&half, nvrtc::cubin(&src, arch)?)?;
        std::fs::rename(&half, &file)?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_kernels_of_its_own() {
        let names: std::collections::BTreeSet<String> = CARDS.iter()
            .map(|&(card, arch, cc)| name(&card_source(card, cc, 1, 1), arch, &tag(cc, "13.5"))).collect();
        assert_eq!(names.len(), CARDS.len(), "{names:?}");
        // A laptop card and a "Ti" take the same kernels as the example.
        for (other, card, cc) in [("NVIDIA GeForce GTX 1080 Ti", "GTX 1060", (6, 1)), ("NVIDIA GeForce GTX 1660 Ti", "GTX 1660", (7, 5)), ("NVIDIA GeForce RTX 5070", "RTX 5060", (12, 0))] {
            assert!(card_source(other, cc, 1, 1) == card_source(card, cc, 1, 1), "{other}");
        }
    }

    #[test]
    fn only_a_card_that_nvrtc_13_dropped_ignores_its_version() {
        assert_eq!(CARDS.iter().filter(|one| needs_nvrtc_12(one.0)).map(|one| one.0).collect::<Vec<_>>(), ["GTX 1060"]);
        assert_eq!(tag((6, 1), "13.5"), tag((6, 1), "12.9"));
        assert_ne!(tag((7, 5), "13.5"), tag((7, 5), "13.4"));
    }
}
