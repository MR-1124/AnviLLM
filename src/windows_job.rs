//! A Windows job: programs in it end together, and can't use up the computer's memory.

use std::os::windows::io::AsRawHandle;
use std::process::Child;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation,
    QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_JOB_MEMORY, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY,
};

const MB: usize = 1024 * 1024;

pub struct Limits {
    pub programs: u32,
    /// Memory for one program, and for all of them together.
    pub one: usize,
    pub all: usize,
}

impl Limits {
    /// For the model's tools.
    pub const TOOLS: Self = Self { programs: 32, one: 2048 * MB, all: 4096 * MB };
    /// For an MCP server. One can start a browser or a game engine, and that has many programs.
    pub const SERVER: Self = Self { programs: 128, one: 4096 * MB, all: 6144 * MB };
    /// For reading one PDF or Word file.
    #[allow(dead_code)] // Not in `tools/page-check`.
    pub const DOCUMENT: Self = Self { programs: 1, one: 768 * MB, all: 768 * MB };
    /// For the hidden browser. A page can ask for memory without end, and the model needs it too.
    pub const BROWSER: Self = Self { programs: 32, one: 1536 * MB, all: 2048 * MB };
}

pub struct Job(HANDLE);

// SAFETY: Windows lets every thread use the handle, and only `drop` closes it, on whichever thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    pub fn new(limits: Limits) -> Option<Self> {
        // SAFETY: the structure is plain numbers, and its size is given to Windows.
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return None;
            }
            let job = Self(handle);
            let mut set = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            set.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                | JOB_OBJECT_LIMIT_PROCESS_MEMORY
                | JOB_OBJECT_LIMIT_JOB_MEMORY;
            set.BasicLimitInformation.ActiveProcessLimit = limits.programs;
            set.ProcessMemoryLimit = limits.one;
            set.JobMemoryLimit = limits.all;
            let worked = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const set).cast(),
                size_of_val(&set) as u32,
            );
            (worked != 0).then_some(job)
        }
    }

    #[allow(dead_code)] // Not in `tools/page-check`.
    pub fn add(&self, child: &Child) -> bool {
        self.add_handle(child.as_raw_handle().cast())
    }

    pub fn add_handle(&self, program: HANDLE) -> bool {
        // SAFETY: both handles are open for as long as their owners live.
        unsafe { AssignProcessToJobObject(self.0, program) != 0 }
    }

    /// The numbers of the programs that run in it now. For `tools/page-check`.
    #[allow(dead_code)]
    pub fn programs(&self) -> Vec<u32> {
        // Two counts of 32 bits, then the numbers.
        let mut list = [0_usize; 65];
        // SAFETY: the list is plain numbers, and its size is given to Windows.
        unsafe {
            let (place, size) = (list.as_mut_ptr().cast(), size_of_val(&list) as u32);
            QueryInformationJobObject(self.0, JobObjectBasicProcessIdList, place, size, std::ptr::null_mut());
        }
        let count = (list[0] >> 32).min(list.len() - 1);
        list[1..=count].iter().map(|&number| number as u32).collect()
    }

    /// The most memory that it had promised to its programs at one time. For `tools/page-check`.
    #[allow(dead_code)]
    pub fn most_memory(&self) -> usize {
        let mut now = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        let size = size_of_val(&now) as u32;
        // SAFETY: the structure is plain numbers, and its size is given to Windows.
        unsafe {
            let place = (&raw mut now).cast();
            QueryInformationJobObject(self.0, JobObjectExtendedLimitInformation, place, size, std::ptr::null_mut());
        }
        now.PeakJobMemoryUsed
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
