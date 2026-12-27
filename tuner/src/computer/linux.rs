//! The parts of a computer with Linux.

use std::ffi::{c_char, c_int, CStr};

use libloading::Library;

fn value(file: &str, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let line = text.lines().find(|line| line.starts_with(name))?;
    Some(line.split_once(':')?.1.trim().to_owned())
}

pub fn processor() -> Option<String> {
    value("/proc/cpuinfo", "model name")
}

/// Linux leaves out what the hardware keeps for itself: 16 GB are shown as about 15.4. So this is a little too small.
pub fn ram_kib() -> Option<u64> {
    let kib = value("/proc/meminfo", "MemTotal")?.split(' ').next()?.parse().ok()?;
    Some(whole_modules(kib))
}

/// The memory that was bought: the next even number of GB, if less than a tenth is missing.
fn whole_modules(kib: u64) -> u64 {
    let pair = 2 << 20;
    let bought = kib.div_ceil(pair) * pair;
    if (bought - kib) * 10 < bought { bought } else { kib }
}

/// The first card of the NVIDIA driver, which is the one that the engine uses, its bytes and its generation.
pub fn card() -> Option<(String, Option<u64>, Option<(i32, i32)>)> {
    type Init = unsafe extern "C" fn(u32) -> c_int;
    type Get = unsafe extern "C" fn(*mut c_int, c_int) -> c_int;
    type Name = unsafe extern "C" fn(*mut c_char, c_int, c_int) -> c_int;
    type Attribute = unsafe extern "C" fn(*mut c_int, c_int, c_int) -> c_int;
    type Memory = unsafe extern "C" fn(*mut usize, c_int) -> c_int;
    // SAFETY: the types are those of the driver's own header. The library stays loaded until the end, and every
    // pointer is to something here that is there until the call returns.
    unsafe {
        let driver = ["libcuda.so.1", "libcuda.so"].into_iter().find_map(|name| Library::new(name).ok())?;
        let init = driver.get::<Init>(b"cuInit\0").ok()?;
        let get = driver.get::<Get>(b"cuDeviceGet\0").ok()?;
        let name_of = driver.get::<Name>(b"cuDeviceGetName\0").ok()?;
        let memory_of = driver.get::<Memory>(b"cuDeviceTotalMem_v2\0").ok()?;
        let attribute = driver.get::<Attribute>(b"cuDeviceGetAttribute\0").ok()?;
        let (mut card, mut name, mut bytes) = (0, [0; 128], 0);
        let found = init(0) == 0 && get(&mut card, 0) == 0 && name_of(name.as_mut_ptr(), 127, card) == 0;
        let answer = found.then(|| {
            // CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR and _MINOR.
            let part = |which| {
                let mut value = 0;
                (attribute(&mut value, which, card) == 0).then_some(value)
            };
            let name = CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned();
            (name, (memory_of(&mut bytes, card) == 0).then_some(bytes as u64), part(75).zip(part(76)))
        });
        // The driver has threads of its own by now, so it is never unloaded.
        std::mem::forget(driver);
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_memory_that_was_bought() {
        let gb = |kib: u64| whole_modules(kib) as f64 / f64::from(1 << 20);
        // Seen on computers with 8, 16, 32 and 64 GB.
        assert_eq!([8_010_000, 16_120_000, 32_760_000, 65_700_000].map(gb), [8.0, 16.0, 32.0, 64.0]);
        assert_eq!(gb(4 << 20), 4.0);
        assert!(gb(3_200_000) < 3.1, "a virtual machine can have any size");
    }
}
