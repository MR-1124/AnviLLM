//! Starts the browser on Windows: locked in before its first step, and with nothing passed on but
//! its two pipes.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Command;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, STILL_ACTIVE};
use windows_sys::Win32::Security::SECURITY_CAPABILITIES;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, InitializeProcThreadAttributeList, ResumeThread, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, BELOW_NORMAL_PRIORITY_CLASS,
    EXTENDED_STARTUPINFO_PRESENT, PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, STARTF_USESTDHANDLES, STARTUPINFOEXW,
};

use super::container::Container;
use crate::windows_job::Job;

const LAST_WAIT: u32 = 3000;

/// It ends when this is dropped.
pub struct Program(OwnedHandle);

impl Program {
    /// `None` while it runs. For `tools/page-check`.
    #[allow(dead_code)]
    pub fn ended_with(&self) -> Option<u32> {
        let mut code = 0;
        // SAFETY: the handle is open.
        let known = unsafe { GetExitCodeProcess(self.0.as_raw_handle().cast(), &mut code) } != 0;
        (known && code != STILL_ACTIVE as u32).then_some(code)
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let handle: HANDLE = self.0.as_raw_handle().cast();
        // SAFETY: the handle is open until the end of this function.
        unsafe {
            TerminateProcess(handle, 1);
            WaitForSingleObject(handle, LAST_WAIT);
        }
    }
}

/// `command` gives the program, its arguments and its whole environment. Only `passed`
/// and `errors`, where it writes its problems, are inherited. Without a container the program could use the network.
pub fn start(command: &Command, passed: [HANDLE; 2], errors: &File, container: Option<&Container>, job: &Job) -> io::Result<Program> {
    let passed = [passed[0], passed[1], errors.as_raw_handle().cast()];
    let program = wide(command.get_program());
    let mut line = quoted(command.get_program());
    for argument in command.get_args() {
        line.push(" ");
        line.push(quoted(argument));
    }
    let mut line = wide(&line);
    let mut around: Vec<u16> = Vec::new();
    for (name, value) in command.get_envs() {
        let Some(value) = value else { continue };
        around.extend(name.encode_wide().chain([u16::from(b'=')]).chain(value.encode_wide()).chain([0]));
    }
    around.push(0);

    // No rights at all: a container without "internetClient" gets no connection from Windows.
    let rights = SECURITY_CAPABILITIES {
        AppContainerSid: container.map_or(null_mut(), Container::sid),
        ..Default::default()
    };
    let flags = CREATE_SUSPENDED | CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | CREATE_UNICODE_ENVIRONMENT
        | EXTENDED_STARTUPINFO_PRESENT;
    let count = if container.is_some() { 2 } else { 1 };
    // SAFETY: everything the lists point to lives until the end of this function. The buffers are
    // as large as Windows asks for, and all texts end with a zero.
    unsafe {
        for handle in passed {
            worked(SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT))?;
        }
        let mut size = 0;
        InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size);
        let mut room = vec![0_usize; size.div_ceil(size_of::<usize>())];
        let list = room.as_mut_ptr().cast();
        worked(InitializeProcThreadAttributeList(list, count, 0, &mut size))?;
        let add = |what: u32, value: *const core::ffi::c_void, size: usize| {
            worked(UpdateProcThreadAttribute(list, 0, what as usize, value, size, null_mut(), null()))
        };
        add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, passed.as_ptr().cast(), size_of_val(&passed))?;
        if container.is_some() {
            add(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, (&raw const rights).cast(), size_of_val(&rights))?;
        }
        let mut start = STARTUPINFOEXW::default();
        start.StartupInfo.cb = size_of_val(&start) as u32;
        start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        start.StartupInfo.hStdError = passed[2];
        start.lpAttributeList = list;
        let mut made = PROCESS_INFORMATION::default();
        worked(CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            1,
            flags,
            around.as_ptr().cast(),
            null(),
            (&raw const start).cast(),
            &mut made,
        ))?;
        let thread = OwnedHandle::from_raw_handle(made.hThread.cast());
        let program = Program(OwnedHandle::from_raw_handle(made.hProcess.cast()));
        // It has not done anything yet, so nothing it starts can be outside the job.
        if !job.add_handle(made.hProcess) || ResumeThread(thread.as_raw_handle().cast()) == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(program)
    }
}

fn worked(answer: i32) -> io::Result<()> {
    if answer == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// The arguments are our own and paths, so there are no quotes in them.
fn quoted(text: &OsStr) -> OsString {
    let mut all = OsString::from("\"");
    all.push(text);
    all.push("\"");
    all
}

pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}
