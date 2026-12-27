//! What the computer is made of, for a result that is shared. Only the names of the parts and
//! their sizes: nothing here may tell whose computer it is.

#[derive(Default)]
pub struct Computer {
    pub card: Option<String>,
    pub card_gb: Option<u64>,
    /// Its generation (`setup/card.rs`).
    pub card_level: Option<(i32, i32)>,
    pub processor: Option<String>,
    pub threads: Option<usize>,
    pub ram_gb: Option<u64>,
}

impl Computer {
    pub fn this() -> Self {
        let (card, card_bytes, card_level) = parts::card().map_or((None, None, None), |(name, bytes, level)| (Some(name), bytes, level));
        Self {
            card,
            card_gb: card_bytes.map(|bytes| rounded(bytes, 1 << 30)),
            card_level,
            processor: parts::processor().map(|name| tidy(&name)).filter(|name| !name.is_empty()),
            threads: std::thread::available_parallelism().ok().map(usize::from),
            ram_gb: parts::ram_kib().map(|kib| rounded(kib, 1 << 20)),
        }
    }

    /// To try the window: a laptop, or `ANVILLM_TUNE_COMPUTER=<GB of RAM>,<GB of the card>`.
    pub fn made_up() -> Self {
        let sizes = std::env::var("ANVILLM_TUNE_COMPUTER").unwrap_or_default();
        let sizes = sizes.split_once(',').and_then(|(ram, card)| Some((ram.parse().ok()?, card.parse().ok()?)));
        let (ram, card) = sizes.unwrap_or((16, 6));
        let name = (card > 0).then(|| "NVIDIA GeForce GTX 1660 Ti".to_owned());
        Self { card: name, card_gb: (card > 0).then_some(card), ram_gb: Some(ram), ..Self::default() }
    }

    pub fn card_with_size(&self) -> Option<String> {
        let card = self.card.as_ref()?;
        Some(self.card_gb.map_or_else(|| card.clone(), |gb| format!("{card}, {gb} GB")))
    }

    /// What matters for a model.
    pub fn in_short(&self) -> String {
        let card = self.card_with_size().unwrap_or_else(|| "No NVIDIA graphics card".to_owned());
        let ram = self.ram_gb.map(|gb| format!("{gb} GB of RAM"));
        [Some(card), ram].into_iter().flatten().collect::<Vec<_>>().join("\n")
    }
}

/// Processors fill their names up with spaces.
fn tidy(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drivers keep a little for themselves, so the sizes are not quite whole.
fn rounded(size: u64, unit: u64) -> u64 {
    (size + unit / 2) / unit
}

#[cfg(windows)]
mod parts {
    use std::ffi::{c_char, c_int, c_void, CStr};

    use windows_sys::core::{s, w, PCSTR};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows_sys::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;

    pub fn processor() -> Option<String> {
        let mut name = [0u16; 256];
        let mut size = std::mem::size_of_val(&name) as u32;
        // SAFETY: `size` is the room in `name` in bytes, and both are there until the call returns.
        let error = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
                w!("ProcessorNameString"),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                name.as_mut_ptr().cast(),
                &mut size,
            )
        };
        let end = name.iter().position(|&letter| letter == 0)?;
        (error == 0).then(|| String::from_utf16_lossy(&name[..end]))
    }

    pub fn ram_kib() -> Option<u64> {
        let mut kib = 0;
        // SAFETY: the number is there until the call returns.
        (unsafe { GetPhysicallyInstalledSystemMemory(&mut kib) } != 0 && kib > 0).then_some(kib)
    }

    /// The first card of the NVIDIA driver, which is the one that the engine uses, its bytes and its generation.
    pub fn card() -> Option<(String, Option<u64>, Option<(i32, i32)>)> {
        type Init = unsafe extern "system" fn(u32) -> c_int;
        type Get = unsafe extern "system" fn(*mut c_int, c_int) -> c_int;
        type Name = unsafe extern "system" fn(*mut c_char, c_int, c_int) -> c_int;
        type Attribute = unsafe extern "system" fn(*mut c_int, c_int, c_int) -> c_int;
        type Memory = unsafe extern "system" fn(*mut usize, c_int) -> c_int;
        // SAFETY: the types are those of the driver's own header. The library stays loaded, and
        // every pointer is to something here that is there until the call returns.
        unsafe {
            let library = LoadLibraryExW(w!("nvcuda.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if library.is_null() {
                return None;
            }
            let find = |name: PCSTR| GetProcAddress(library, name).map(|found| found as *const c_void);
            let init: Init = std::mem::transmute(find(s!("cuInit"))?);
            let get: Get = std::mem::transmute(find(s!("cuDeviceGet"))?);
            let name_of: Name = std::mem::transmute(find(s!("cuDeviceGetName"))?);
            let memory_of: Memory = std::mem::transmute(find(s!("cuDeviceTotalMem_v2"))?);
            let attribute: Attribute = std::mem::transmute(find(s!("cuDeviceGetAttribute"))?);
            let (mut card, mut name, mut bytes) = (0, [0; 128], 0);
            let found = init(0) == 0 && get(&mut card, 0) == 0 && name_of(name.as_mut_ptr(), 127, card) == 0;
            if !found {
                return None;
            }
            let name = CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned();
            // CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR and _MINOR.
            let part = |which| {
                let mut value = 0;
                (attribute(&mut value, which, card) == 0).then_some(value)
            };
            let level = part(75).zip(part(76));
            Some((name, (memory_of(&mut bytes, card) == 0).then_some(bytes as u64), level))
        }
    }
}

/// Only to try the window.
#[cfg(not(windows))]
mod parts {
    fn value(file: &str, name: &str) -> Option<String> {
        let text = std::fs::read_to_string(file).ok()?;
        let line = text.lines().find(|line| line.starts_with(name))?;
        Some(line.split_once(':')?.1.trim().to_owned())
    }

    pub fn processor() -> Option<String> {
        value("/proc/cpuinfo", "model name")
    }

    pub fn ram_kib() -> Option<u64> {
        value("/proc/meminfo", "MemTotal")?.split(' ').next()?.parse().ok()
    }

    pub fn card() -> Option<(String, Option<u64>, Option<(i32, i32)>)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_sizes_are_tidy() {
        assert_eq!(tidy("AMD Ryzen 5 4600H with Radeon Graphics         "), "AMD Ryzen 5 4600H with Radeon Graphics");
        assert_eq!((rounded(6143 << 20, 1 << 30), rounded(16 << 20, 1 << 20)), (6, 16));
    }

    #[test]
    fn says_what_matters_for_a_model() {
        let computer = Computer { card: Some("Card".into()), card_gb: Some(6), ram_gb: Some(16), ..Computer::default() };
        assert_eq!(computer.in_short(), "Card, 6 GB\n16 GB of RAM");
        assert_eq!(Computer::default().in_short(), "No NVIDIA graphics card");
    }

    #[test]
    fn finds_this_computer() {
        let computer = Computer::this();
        assert!(computer.threads > Some(0) && computer.ram_gb.is_some());
    }
}
