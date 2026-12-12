//! Port of the InitializeXamlDiagnosticsEx retry loop in upstream tapsite.cpp.
//!
//! Invoked by the thread-specific hook bootstrap outside the loader lock.

use crate::com::E_FAIL;
use std::{os::windows::ffi::OsStrExt, path::Path, ptr, thread, time::Duration};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::{FreeLibrary, GetLastError, HMODULE},
        System::{
            LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
            Threading::GetCurrentProcessId,
        },
    },
};

pub(crate) const TAP_SITE_CLSID: GUID = GUID {
    data1: 0x31213658,
    data2: 0xfd16,
    data3: 0x4328,
    data4: [0xb5, 0xe2, 0xed, 0x29, 0x03, 0xad, 0xbd, 0x2d],
};

// xamlOM.h passes CLSID BY VALUE here, not REFIID.
type Initialize =
    unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, GUID, *const u16) -> i32;

struct Module(HMODULE);
impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

fn win32_error() -> i32 {
    let error = unsafe { GetLastError() };
    if error == 0 {
        E_FAIL
    } else {
        (0x80070000 | (error & 0xffff)) as i32
    }
}

fn retry(
    attempts: u8,
    mut initialize: impl FnMut(u8) -> i32,
    mut delay: impl FnMut(),
) -> Result<(), i32> {
    let mut last = E_FAIL;
    for attempt in 1..=attempts {
        last = initialize(attempt);
        if last >= 0 {
            return Ok(());
        }
        if attempt < attempts {
            delay();
        }
    }
    Err(last)
}

/// Initializes diagnostics in the CURRENT process.
///
/// # Safety
/// Must be called outside the loader lock in the intended XAML host process,
/// with a trusted DLL that implements TAP_SITE_CLSID and a working class factory.
pub(crate) unsafe fn initialize_current_process(tap_dll: &Path) -> Result<(), i32> {
    let path: Vec<u16> = tap_dll.as_os_str().encode_wide().chain(Some(0)).collect();
    if !tap_dll.is_absolute() || path[..path.len() - 1].contains(&0) {
        return Err(0x80070057u32 as i32);
    }
    let module = LoadLibraryExW(
        windows_sys::core::w!("Windows.UI.Xaml.dll"),
        ptr::null_mut(),
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    );
    if module.is_null() {
        return Err(win32_error());
    }
    let module = Module(module);
    let symbol = GetProcAddress(
        module.0,
        windows_sys::core::s!("InitializeXamlDiagnosticsEx"),
    )
    .ok_or_else(win32_error)?;
    let initialize: Initialize = std::mem::transmute(symbol);
    let pid = GetCurrentProcessId();
    retry(
        60,
        |attempt| {
            let endpoint: Vec<u16> = format!("VisualDiagConnection{attempt}")
                .encode_utf16()
                .chain(Some(0))
                .collect();
            // A fresh thread is essential: XAML diagnostics can initialize only
            // once per thread, even if that thread is reused for another attempt.
            thread::scope(|scope| {
                scope
                    .spawn(|| {
                        initialize(
                            endpoint.as_ptr(),
                            pid,
                            ptr::null(),
                            path.as_ptr(),
                            TAP_SITE_CLSID,
                            ptr::null(),
                        )
                    })
                    .join()
                    .unwrap_or(E_FAIL)
            })
        },
        || thread::sleep(Duration::from_millis(500)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_immediately_after_success() {
        let mut attempts = Vec::new();
        let mut waits = 0;
        let result = retry(
            60,
            |attempt| {
                attempts.push(attempt);
                if attempt == 3 {
                    0
                } else {
                    E_FAIL
                }
            },
            || waits += 1,
        );
        assert_eq!(result, Ok(()));
        assert_eq!(attempts, [1, 2, 3]);
        assert_eq!(waits, 2);
    }

    #[test]
    fn exhausts_attempts_without_a_final_sleep() {
        let mut waits = 0;
        assert_eq!(retry(3, |_| E_FAIL, || waits += 1), Err(E_FAIL));
        assert_eq!(waits, 2);
    }
}
