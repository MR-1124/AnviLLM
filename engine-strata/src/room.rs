//! How much of the graphics card the experts get. The more of them lie there, the faster is writing.
//!
//! Automatic takes what is free of the card, minus what the model needs besides the experts
//! (`measured.rs`), minus the safety margin `SAFETY` (the same 64 MiB RustingStrata keeps on Windows).
//! On the laptop it was measured on that gives 2376 MiB, not above the 2394 MiB that were safe
//!. For another model or other settings, or when the free memory can't be found
//! out, RustingStrata decides. `expert-room-mib` sets a room by hand, and always counts.

use anyhow::Result;

const NAME: &str = "STRATA_EXPERT_MB";
const STEP: usize = 256;
/// Kept free above the measured rest, the Windows slack RustingStrata also keeps.
const SAFETY: usize = 64;
/// Below this RustingStrata decides, which leaves its own margin but is always safe.
const LEAST: usize = 512;

/// The free video memory in MiB as the driver reports it before the model is loaded.
pub fn free_vram_mib() -> Option<usize> {
    use std::process::Command;
    let mut command = Command::new("nvidia-smi");
    command.args(["--query-gpu=memory.free", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let out = command.output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()?.lines().next()?.trim().parse().ok()
}

/// The automatic room on a card with `free_mib` MiB free, for a model that needs `rest` besides its
/// experts; `None` when too little is free.
fn automatic(free_mib: usize, rest: usize) -> Option<usize> {
    let room = free_mib.checked_sub(rest + SAFETY)?;
    (room >= LEAST).then_some(room)
}

/// The sizes to try, best first: the `fixed` one, else automatic; then 256 MiB less twice, and
/// `None`: RustingStrata decides.
fn sizes(fixed: Option<usize>, rest: Option<usize>, free_mib: Option<usize>) -> Vec<Option<usize>> {
    let first = fixed.or_else(|| automatic(free_mib?, rest?));
    let Some(first) = first.filter(|&size| size >= LEAST) else {
        return vec![None];
    };
    let mut sizes: Vec<Option<usize>> = (0..3)
        .filter_map(|n| first.checked_sub(n * STEP))
        .filter(|&size| size >= LEAST)
        .map(Some)
        .collect();
    sizes.push(None);
    sizes
}

/// What `load_with_room` asked for and how it ended, for the debug line.
pub struct Room {
    pub first: Option<usize>,
    pub used: Option<usize>,
    pub tries: usize,
}

/// Calls `load` with less for the experts each time the card is too full. Its argument says
/// whether RustingStrata watches over the free memory itself. `fixed` is the user's own room, `rest`
/// what the model needs besides the experts, if that was measured.
pub fn load_with_room<T>(
    fixed: Option<usize>,
    rest: Option<usize>,
    free_mib: Option<usize>,
    mut load: impl FnMut(bool) -> Result<T>,
) -> Result<(T, Room)> {
    let sizes = sizes(fixed, rest, free_mib);
    let first = sizes.first().copied().flatten();
    let last = sizes.len() - 1;
    for (at, size) in sizes.into_iter().enumerate() {
        match size {
            Some(size) => std::env::set_var(NAME, size.to_string()),
            None => std::env::remove_var(NAME),
        }
        match load(size.is_none()) {
            Err(problem) if at < last && is_full(&problem) => {}
            result => {
                let value = result?;
                return Ok((value, Room { first, used: size, tries: at + 1 }));
            }
        }
    }
    unreachable!("the last size returns")
}

/// The words of the driver and of RustingStrata's own check, as in `vram_short` of its `main.rs`.
pub fn is_full(problem: &anyhow::Error) -> bool {
    let text = format!("{problem:#}").to_lowercase();
    ["out_of_memory", "out of memory", "outofmemory", "out_of_device_memory", "of vram free, under the"]
        .iter()
        .any(|words| text.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in `measured.rs`.
    const REST: usize = 3526;

    #[test]
    fn automatic_takes_what_is_free_with_a_safety_margin() {
        // This laptop: 5966 MiB free; 5966 - 3526 - 64 = 2376, not above the measured-safe 2394.
        assert_eq!(automatic(5966, REST), Some(2376));
        // Another program holds about 270 MiB: less room, still automatic.
        assert_eq!(automatic(5700, REST), Some(2110));
        // A bigger card gets more.
        assert_eq!(automatic(12_000, REST), Some(8410));
        // Too little room: RustingStrata decides.
        assert_eq!(automatic(4000, REST), None);
        assert_eq!(automatic(3590, REST), None);
    }

    #[test]
    fn takes_the_most_that_fits_the_free_card_and_steps_down() {
        // Full card on this laptop (6144 MiB minus the driver's 178).
        assert_eq!(sizes(None, Some(REST), Some(5966)), [Some(2376), Some(2120), Some(1864), None]);
        assert_eq!(sizes(None, Some(REST), Some(5700)), [Some(2110), Some(1854), Some(1598), None]);
        // Too little room even for the smallest size, no answer from the driver, or not a measured model.
        assert_eq!(sizes(None, Some(REST), Some(4000)), [None]);
        assert_eq!(sizes(None, Some(REST), None), [None]);
        assert_eq!(sizes(None, None, Some(5966)), [None]);
    }

    #[test]
    fn the_users_own_room_always_counts() {
        for (rest, free) in [(Some(REST), Some(5966)), (None, Some(5966)), (None, None)] {
            assert_eq!(sizes(Some(1626), rest, free), [Some(1626), Some(1370), Some(1114), None]);
            assert_eq!(sizes(Some(2650), rest, free), [Some(2650), Some(2394), Some(2138), None]);
            assert_eq!(sizes(Some(512), rest, free), [Some(512), None]);
        }
    }

    #[test]
    fn takes_less_when_the_card_is_full() {
        let mut tried = Vec::new();
        let (result, room) = load_with_room(None, Some(REST), Some(5966), |auto| -> Result<()> {
            tried.push((std::env::var(NAME).ok(), auto));
            anyhow::ensure!(auto, "CUDA_ERROR_OUT_OF_MEMORY");
            Ok(())
        })
        .unwrap();
        let () = result;
        let size = |size: &str| (Some(size.to_owned()), false);
        assert_eq!(tried, [size("2376"), size("2120"), size("1864"), (None, true)]);
        assert_eq!((room.first, room.used, room.tries), (Some(2376), None, 4));

        let mut times = 0;
        let other = load_with_room(None, Some(REST), Some(5966), |_| -> Result<()> { times += 1; anyhow::bail!("the file is broken") });
        assert!(other.is_err() && times == 1);

        let (_, room) = load_with_room(None, Some(REST), Some(5966), |_| Ok(())).unwrap();
        assert_eq!((room.first, room.used, room.tries), (Some(2376), Some(2376), 1));
    }
}
