//! Which of the browser's programs talks to which computer. Windows' own list of the programs in
//! our job says what belongs to it, so the user's browser can't be mixed in.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

use crate::windows_job::Job;

const LOOK: Duration = Duration::from_millis(40);

/// Every address outside this computer that was seen, with the program that called it.
pub fn watch(job: &Job, end: &AtomicBool) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    while !end.load(Ordering::Relaxed) {
        let programs = job.programs();
        for (program, address, port) in calls().into_iter().filter(|(program, ..)| programs.contains(program)) {
            if !address.is_loopback() && !address.is_unspecified() {
                seen.insert(format!("{address}:{port}  by {} (number {program})", part(program)));
            }
        }
        std::thread::sleep(LOOK);
    }
    seen
}

fn calls() -> Vec<(u32, IpAddr, u16)> {
    let port = |port: u32| u16::from_be(port as u16);
    let four = table::<MIB_TCPROW_OWNER_PID>(AF_INET);
    let four = four.iter().map(|row| (row.dwOwningPid, Ipv4Addr::from(u32::from_be(row.dwRemoteAddr)).into(), port(row.dwRemotePort)));
    let six = table::<MIB_TCP6ROW_OWNER_PID>(AF_INET6);
    let six = six.iter().map(|row| (row.dwOwningPid, Ipv6Addr::from(row.ucRemoteAddr).into(), port(row.dwRemotePort)));
    four.chain(six).collect()
}

/// A count of 32 bits, then the rows. Both kinds of rows only need places for 32 bits.
fn table<Row: Copy>(family: u16) -> Vec<Row> {
    let mut room = vec![0_u32; 64 * 1024];
    let mut size = (room.len() * 4) as u32;
    // SAFETY: Windows gets the true size of the room, and only the rows it counted are read.
    unsafe {
        let place = room.as_mut_ptr().cast();
        if GetExtendedTcpTable(place, &mut size, 0, u32::from(family), TCP_TABLE_OWNER_PID_ALL, 0) != 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(room.as_ptr().add(1).cast::<Row>(), room[0] as usize).to_vec()
    }
}

/// What the browser has started this program for, from its command line.
fn part(program: u32) -> String {
    let line = command_line(program).unwrap_or_default();
    let value = |name: &str| line.split(name).nth(1).and_then(|rest| rest.split([' ', '"']).next()).map(str::to_owned);
    match (value("--type="), value("--utility-sub-type=")) {
        _ if line.is_empty() => "a program that has ended".to_owned(),
        (None, _) => "the browser's main program".to_owned(),
        (Some(kind), None) => kind,
        (Some(kind), Some(which)) => format!("{kind} {which}"),
    }
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(program: *mut core::ffi::c_void, what: u32, room: *mut core::ffi::c_void, size: u32, used: *mut u32) -> i32;
}

fn command_line(program: u32) -> Option<String> {
    const COMMAND_LINE: u32 = 60;
    let mut room = vec![0_u64; 4096];
    // SAFETY: Windows gets the true size of the room. It begins with a length in bytes and the
    // address of the text, which is in the room too.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, program);
        if handle.is_null() {
            return None;
        }
        let size = (room.len() * 8) as u32;
        let result = NtQueryInformationProcess(handle.cast(), COMMAND_LINE, room.as_mut_ptr().cast(), size, std::ptr::null_mut());
        CloseHandle(handle);
        let (length, text) = (room[0] as u16, room[1] as *const u16);
        if result < 0 || text.is_null() {
            return None;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(text, usize::from(length) / 2)))
    }
}
