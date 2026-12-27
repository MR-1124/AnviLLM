//! Hands a file to the system, the same as a double click on it. This can take a while.

use std::path::Path;

#[cfg(windows)]
pub fn launch(file: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{ShellExecuteW, SE_ERR_NOASSOC};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |text: &Path| text.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let name = wide(file);
    let folder = wide(file.parent().unwrap_or(file));
    // SAFETY: Both texts end in a zero and live until the call is over. Some programs are started
    // through COM, which is set up for this thread and taken down again only if that worked.
    let code = unsafe {
        let com = CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let code = ShellExecuteW(null_mut(), null(), name.as_ptr(), null(), folder.as_ptr(), SW_SHOWNORMAL);
        if com >= 0 {
            CoUninitialize();
        }
        code as usize
    };
    match code {
        33.. => Ok(()),
        code if code == SE_ERR_NOASSOC as usize => Err("Windows has no program for such files".to_owned()),
        code => Err(format!("Windows error {code}")),
    }
}

/// `xdg-open` belongs to every Linux desktop and knows the user's own programs.
#[cfg(not(windows))]
pub fn launch(file: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let mut command = Command::new("xdg-open");
    command.arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) if status.code() == Some(3) => Err("there is no program for such files".to_owned()),
        Ok(_) => Err("xdg-open did not manage it".to_owned()),
        Err(error) => Err(format!("xdg-open: {error}")),
    }
}
