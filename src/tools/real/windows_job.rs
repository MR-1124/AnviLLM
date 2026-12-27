//! A Windows job: programs in it end together, and can't use up the computer's memory.

use std::os::windows::io::AsRawHandle;
use std::process::Child;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_JOB_MEMORY, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY,
};

const MOST_PROGRAMS: u32 = 32;
const GB: usize = 1024 * 1024 * 1024;

pub struct Job(HANDLE);

impl Job {
    pub fn new() -> Option<Self> {
        // SAFETY: the structure is plain numbers, and its size is given to Windows.
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return None;
            }
            let job = Self(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                | JOB_OBJECT_LIMIT_PROCESS_MEMORY
                | JOB_OBJECT_LIMIT_JOB_MEMORY;
            limits.BasicLimitInformation.ActiveProcessLimit = MOST_PROGRAMS;
            limits.ProcessMemoryLimit = 2 * GB;
            limits.JobMemoryLimit = 4 * GB;
            let set = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            );
            (set != 0).then_some(job)
        }
    }

    pub fn add(&self, child: &Child) -> bool {
        // SAFETY: both handles are open for as long as their owners live.
        unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle().cast()) != 0 }
    }

    pub fn end(&self) {
        // SAFETY: the handle is open.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: closed only here. Windows ends what is left in the job.
        unsafe { CloseHandle(self.0) };
    }
}
