//! Builds the graphics card's code for the common cards, so that a first start doesn't have to. It needs NVRTC, but no
//! graphics card and no model. 4 to 6 minutes, with one processor core for each kind of card. Files that are there
//! already stay.
//!
//! Usage: card_code <folder>
//! `ANVILLM_NVRTC_12` is the path of an NVRTC from CUDA 12, the only one that builds for GTX 10. Without it that card is
//! left out, with a warning.
//! `package-strata.ps1` runs it.

use std::path::Path;
use std::process::Command;

use anvillm_engine_strata::card_code;

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [folder, card] => {
            let file = card_code::build(card, Path::new(folder))?;
            println!("{card}: {}", file.display());
        }
        // One process for each, because NVRTC builds on one core.
        [folder] => {
            std::fs::create_dir_all(folder)?;
            let program = std::env::current_exe()?;
            let old = std::env::var_os("ANVILLM_NVRTC_12").filter(|path| !path.is_empty());
            let builds = card_code::cards()
                .filter_map(|card| {
                    let mut build = Command::new(&program);
                    build.args([folder, card]);
                    if card_code::needs_nvrtc_12(card) {
                        let Some(old) = &old else {
                            eprintln!("No code for {card}: ANVILLM_NVRTC_12 is not set");
                            return None;
                        };
                        build.env("STRATA_NVRTC", old);
                    }
                    Some(build.spawn().map(|build| (card, build)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            // All of them are waited for, also when one has failed.
            let ended: Vec<_> = builds.into_iter().map(|(card, mut build)| (card, build.wait())).collect();
            for (card, ended) in ended {
                anyhow::ensure!(ended?.success(), "no code for {card}");
            }
        }
        _ => anyhow::bail!("usage: card_code <folder>"),
    }
    Ok(())
}
