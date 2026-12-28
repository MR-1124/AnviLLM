//! Lets programs in a locked room read and start what is in one folder. Folders of installed
//! programs have this right already, a folder of the user's has not.

use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    GetNamedSecurityInfoW, SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W, GRANT_ACCESS, SE_FILE_OBJECT,
    TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::{
    CreateWellKnownSid, WinBuiltinAnyPackageSid, DACL_SECURITY_INFORMATION, SECURITY_MAX_SID_SIZE,
    SUB_CONTAINERS_AND_OBJECTS_INHERIT,
};

/// GENERIC_READ and GENERIC_EXECUTE. Nothing in there can be changed from the room.
const READ_AND_START: u32 = 0x8000_0000 | 0x2000_0000;

/// It also holds for everything that is in `folder` already.
pub fn reading(folder: &Path) -> Result<(), String> {
    let name = crate::page_check::look::program::wide(folder);
    // The size in whole numbers, so that it starts where Windows wants it.
    let mut everyone_locked = [0_u32; (SECURITY_MAX_SID_SIZE as usize).div_ceil(4)];
    let sid = everyone_locked.as_mut_ptr().cast();
    let mut size = SECURITY_MAX_SID_SIZE;
    let (mut about, mut before, mut after) = (null_mut(), null_mut(), null_mut());
    // SAFETY: the name ends with a zero, the other addresses are places of our own or were given by
    // Windows, and what Windows has given is freed once.
    let result = unsafe {
        if CreateWellKnownSid(WinBuiltinAnyPackageSid, null_mut(), sid, &mut size) == 0 {
            return Err("Windows has no app containers".to_owned());
        }
        let mut result = GetNamedSecurityInfoW(
            name.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), &mut before, null_mut(), &mut about,
        );
        if result == 0 {
            let rule = EXPLICIT_ACCESS_W {
                grfAccessPermissions: READ_AND_START,
                grfAccessMode: GRANT_ACCESS,
                grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
                Trustee: TRUSTEE_W {
                    TrusteeForm: TRUSTEE_IS_SID,
                    TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
                    ptstrName: sid.cast(),
                    ..Default::default()
                },
            };
            result = SetEntriesInAclW(1, &rule, before, &mut after);
        }
        if result == 0 {
            result = SetNamedSecurityInfoW(
                name.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), after, null(),
            );
        }
        LocalFree(after.cast());
        LocalFree(about);
        result
    };
    if result == 0 { Ok(()) } else { Err(format!("Windows didn't give the app container access to the folder ({result})")) }
}
