//! Whether the computer runs on its battery. It is much slower then, so nothing can be learned.

#[cfg(windows)]
pub fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: the structure is only numbers, and it is there until the call returns.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        // 0: the charger is not plugged in. 255: Windows doesn't know.
        GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 0
    }
}

/// No charger that is plugged in, and a battery that is being used.
#[cfg(not(windows))]
pub fn on_battery() -> bool {
    let read = |place: &std::path::Path, name| std::fs::read_to_string(place.join(name)).unwrap_or_default().trim().to_owned();
    let parts: Vec<_> = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    let charger = parts.iter().any(|part| read(part, "type") != "Battery" && read(part, "online") == "1");
    // The battery of a mouse says "Device".
    let used = |part: &std::path::PathBuf| read(part, "type") == "Battery" && read(part, "scope") != "Device" && read(part, "status") == "Discharging";
    !charger && parts.iter().any(used)
}
