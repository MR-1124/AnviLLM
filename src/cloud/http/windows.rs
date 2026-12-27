//! WinHTTP, which every Windows has.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::core::w;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

use super::{Ask, Failure, Piece, Stop};

/// Milliseconds. A model may think for a while before its first word, but not forever.
const LOOK_UP: i32 = 15_000;
const CONNECT: i32 = 15_000;
const SEND: i32 = 60_000;
const ANSWER: i32 = 300_000;

/// Closes the session or the connection in the end.
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and only this closes it.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub(super) fn carry_out(ask: &Ask, stop: &Stop, tell: &mut dyn FnMut(Piece) -> bool) -> Result<(), Failure> {
    let address = &ask.address;
    let headers: String = ask.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
    let (host, method) = (wide(&address.host), wide(ask.method));
    let (path, headers) = (wide(&format!("{}{}", address.path, ask.path)), wide(&headers));
    let length = u32::try_from(ask.body.len()).map_err(|_| Failure::Broken)?;
    // SAFETY: all texts end with a zero and live until the end of this function, like the body.
    // Every handle is checked before it is used.
    unsafe {
        let session = open(WinHttpOpen(w!("local-chat/1.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, LOOK_UP, CONNECT, SEND, ANSWER);
        let connection = open(WinHttpConnect(session.0, host.as_ptr(), address.port, 0))?;
        let safe = if address.secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request =
            WinHttpOpenRequest(connection.0, method.as_ptr(), path.as_ptr(), null(), null(), null(), safe);
        if request.is_null() {
            return Err(problem());
        }
        // From here on the request is closed by `stop`: early, or when this function is done.
        let number = request as usize;
        if !stop.closes_with(move || {
            WinHttpCloseHandle(number as *mut c_void);
        }) {
            return Err(Failure::Broken);
        }
        // The key must never follow a redirect to another server.
        let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        let size = size_of::<u32>() as u32;
        check(WinHttpSetOption(request, WINHTTP_OPTION_REDIRECT_POLICY, (&raw const never).cast(), size))?;
        let body = if ask.body.is_empty() { null() } else { ask.body.as_ptr().cast() };
        check(WinHttpSendRequest(request, headers.as_ptr(), u32::MAX, body, length, length, 0))?;
        check(WinHttpReceiveResponse(request, null_mut()))?;

        let status = number_in(request, WINHTTP_QUERY_STATUS_CODE).ok_or(Failure::Broken)?;
        let retry_after = number_in(request, WINHTTP_QUERY_RETRY_AFTER);
        let mut going = tell(Piece::Head { status: status as u16, retry_after });
        let mut buffer = vec![0_u8; 8192];
        while going {
            // Asking first gives every piece at once. Reading alone may wait for a full buffer.
            let (mut ready, mut count) = (0, 0);
            check(WinHttpQueryDataAvailable(request, &mut ready))?;
            let most = ready.min(buffer.len() as u32);
            if most > 0 {
                check(WinHttpReadData(request, buffer.as_mut_ptr().cast(), most, &mut count))?;
            }
            if count == 0 {
                break;
            }
            going = tell(Piece::Data(buffer[..count as usize].to_vec()));
        }
    }
    Ok(())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn open(handle: *mut c_void) -> Result<Handle, Failure> {
    if handle.is_null() { Err(problem()) } else { Ok(Handle(handle)) }
}

fn check(worked: i32) -> Result<(), Failure> {
    if worked == 0 { Err(problem()) } else { Ok(()) }
}

/// SAFETY: `request` must be open and have an answer.
unsafe fn number_in(request: *mut c_void, what: u32) -> Option<u32> {
    let (mut number, mut size) = (0_u32, size_of::<u32>() as u32);
    let into = (&raw mut number).cast();
    let found = WinHttpQueryHeaders(request, what | WINHTTP_QUERY_FLAG_NUMBER, null(), into, &mut size, null_mut());
    (found != 0).then_some(number)
}

fn problem() -> Failure {
    // SAFETY: it only reads a number of this thread.
    match unsafe { GetLastError() } {
        ERROR_WINHTTP_NAME_NOT_RESOLVED => Failure::Offline,
        ERROR_WINHTTP_CANNOT_CONNECT => Failure::NotReached,
        ERROR_WINHTTP_TIMEOUT => Failure::Slow,
        ERROR_WINHTTP_SECURE_FAILURE => Failure::NotSafe,
        ERROR_WINHTTP_CONNECTION_ERROR | ERROR_WINHTTP_OPERATION_CANCELLED => Failure::Broken,
        other => Failure::Other(other),
    }
}
