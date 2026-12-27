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

#[cfg(not(windows))]
pub fn on_battery() -> bool {
    false
}
