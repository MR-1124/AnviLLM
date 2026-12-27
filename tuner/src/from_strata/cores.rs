//! The processor's real cores, and which numbers of threads are worth a try. From RustingStrata's
//! `src/main.rs` (`physical_cores`, `count_info_records`, `cpu_topology_groups`, `thread_candidates`).

/// Physical cores, not SMT siblings: the CPU expert workers are memory-bound, and oversubscribing them with the
/// hyperthreads slows the CPU/GPU token loop.
pub fn physical_cores() -> Option<usize> {
    let groups = groups();
    let avail = std::thread::available_parallelism().map_or(usize::MAX, |n| n.get());
    (groups > 0).then(|| groups.min(avail))
}

#[cfg(windows)]
fn groups() -> usize {
    use windows_sys::Win32::System::SystemInformation::{GetLogicalProcessorInformationEx, RelationProcessorCore};
    let mut len = 0u32;
    // SAFETY: without a buffer the call only says how long it has to be.
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len) };
    // Numbers of 8 bytes, because the records have to begin at such an address.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` has room for `len` bytes and is there until the call returns.
    if len == 0 || unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, buf.as_mut_ptr().cast(), &mut len) } == 0 {
        return 0;
    }
    let bytes: Vec<u8> = buf.iter().flat_map(|part| part.to_ne_bytes()).collect();
    count_info_records(&bytes[..(len as usize).min(bytes.len())])
}

#[cfg(not(windows))]
fn groups() -> usize {
    cpu_topology_groups(std::path::Path::new("/sys/devices/system/cpu"))
}

/// Records in a `GetLogicalProcessorInformationEx` buffer: each starts with its relationship and its size (two u32).
#[cfg_attr(not(windows), allow(dead_code))]
fn count_info_records(buf: &[u8]) -> usize {
    let (mut off, mut n) = (0, 0);
    while let Some(size) = buf.get(off + 4..off + 8).map(|b| u32::from_ne_bytes(b.try_into().unwrap()) as usize) {
        if size < 8 { break; }
        off += size;
        n += 1;
    }
    n
}

/// Distinct `thread_siblings_list` values under `dir` (one per physical core).
#[cfg(not(windows))]
fn cpu_topology_groups(dir: &std::path::Path) -> usize {
    let groups: std::collections::BTreeSet<String> = std::fs::read_dir(dir).into_iter().flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let n = name.to_str()?.strip_prefix("cpu")?;
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) { return None; }
            std::fs::read_to_string(e.path().join("topology/thread_siblings_list")).ok().map(|s| s.trim().to_string())
        })
        .collect();
    groups.len()
}

/// Half the physical cores up to all of them. None below 3 cores.
pub fn thread_candidates(cores: usize) -> Vec<usize> {
    if cores < 3 { return vec![]; }
    let mut v = vec![cores, cores - 1, cores - 2, (cores * 3).div_ceil(4), cores.div_ceil(2)];
    v.retain(|&n| (2..=cores).contains(&n));
    v.sort_unstable();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_candidates_run_from_half_the_cores_to_all_of_them() {
        assert_eq!(thread_candidates(2), Vec::<usize>::new());
        assert_eq!(thread_candidates(3), vec![2, 3]);
        assert_eq!(thread_candidates(6), vec![3, 4, 5, 6]);
        assert_eq!(thread_candidates(16), vec![8, 12, 14, 15, 16]);
    }

    /// One `GetLogicalProcessorInformationEx` record per core, each as long as its size field says.
    #[test]
    fn info_records_follow_their_sizes() {
        let rec = |size: u32| { let mut r = vec![0u8; size as usize]; r[4..8].copy_from_slice(&size.to_ne_bytes()); r };
        let buf: Vec<u8> = [48, 48, 80, 48].into_iter().flat_map(rec).collect();
        assert_eq!(count_info_records(&buf), 4);
        assert_eq!(count_info_records(&buf[..100]), 2);  // the third header is cut off
        assert_eq!(count_info_records(&[0; 16]), 0);  // a zero size ends the walk
    }
}
