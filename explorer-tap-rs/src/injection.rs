//! Thread-specific hook bootstrap. No remote memory allocation or Detours.
use crate::{
    com::{check, E_FAIL, E_POINTER},
    transport,
};
use std::{
    collections::HashSet,
    ffi::{c_void, OsString},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr,
    sync::{Mutex, OnceLock},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::{CloseHandle, GetLastError, HANDLE, HMODULE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::{
                GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                GET_MODULE_HANDLE_EX_FLAG_PIN,
            },
            Threading::{
                CreateEventW, GetCurrentProcessId, GetCurrentThreadId, OpenProcess,
                QueryFullProcessImageNameW, SetEvent, WaitForSingleObject,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::WindowsAndMessaging::*,
    },
};
// A separate XAML diagnostics server is required for each Explorer UI thread.
// Keep the set process-wide so a failed asynchronous bootstrap can be retried
// after the hook is installed again.
static STARTED: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
fn mark_started(thread: u32) -> bool {
    STARTED
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .map(|mut started| started.insert(thread))
        .unwrap_or(false)
}
fn clear_started(thread: u32) {
    if let Some(started) = STARTED.get() {
        if let Ok(mut started) = started.lock() {
            started.remove(&thread);
        }
    }
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn event(pid: u32) -> Result<Handle, i32> {
    let name: Vec<u16> = format!("Local\\{}.{pid}", transport::SERVER_CLASS)
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let event = unsafe { CreateEventW(ptr::null(), 1, 0, name.as_ptr()) };
    if event.is_null() {
        Err(last_error())
    } else {
        Ok(Handle(event))
    }
}
fn last_error() -> i32 {
    let error = unsafe { GetLastError() };
    if error == 0 {
        E_FAIL
    } else {
        (0x80070000 | (error & 0xffff)) as i32
    }
}
fn module() -> Result<HMODULE, i32> {
    let mut module = ptr::null_mut();
    unsafe {
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            RustTapHook as *const () as *const u16,
            &mut module,
        ) == 0
        {
            return Err(last_error());
        }
    }
    Ok(module)
}
fn location(module: HMODULE) -> Result<PathBuf, i32> {
    let mut text = vec![0u16; 32768];
    let size = unsafe { GetModuleFileNameW(module, text.as_mut_ptr(), text.len() as u32) };
    if size == 0 || size as usize == text.len() {
        return Err(last_error());
    }
    Ok(PathBuf::from(OsString::from_wide(&text[..size as usize])))
}
pub(crate) fn subscription_finished(result: Result<(), i32>) {
    if let Err(hr) = result {
        trace(&format!(
            "Visual-tree subscription failed: 0x{:08X}",
            hr as u32
        ));
    }
    if let Ok(event) = event(unsafe { GetCurrentProcessId() }) {
        unsafe {
            SetEvent(event.0);
        }
    }
}
pub(crate) fn trace(message: &str) {
    if std::env::var_os("RUST_TAP_TEST_DLL").is_some() {
        eprintln!("explorer-tap-rs: {message}");
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OutputDebugStringW(text: *const u16);
    }
    let text: Vec<u16> = format!("explorer-tap-rs: {message}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        OutputDebugStringW(text.as_ptr());
    }
}
/// Hook callback executed by Windows on the target Explorer thread.
///
/// # Safety
/// May only be invoked by Windows with the WH_CALLWNDPROC callback ABI.
#[no_mangle]
pub unsafe extern "system" fn RustTapHook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let thread = GetCurrentThreadId();
    let first_callback = code >= 0 && mark_started(thread);
    if first_callback {
        let result = std::panic::catch_unwind(|| {
            let path = location(module()?)?;
            std::thread::Builder::new()
                .name("TAP diagnostics bootstrap".into())
                .spawn(move || {
                    let result = crate::diagnostics::initialize_current_process(&path);
                    if let Err(hr) = result {
                        clear_started(thread);
                        subscription_finished(Err(hr));
                    }
                })
                .map_err(|_| E_FAIL)?;
            Ok::<_, i32>(())
        })
        .unwrap_or(Err(E_FAIL));
        if let Err(hr) = result {
            clear_started(thread);
            subscription_finished(Err(hr));
        }
    }
    CallNextHookEx(ptr::null_mut(), code, w, l)
}
fn explorer_thread(window: HWND) -> Result<(u32, u32), i32> {
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(window, &mut pid) };
    if thread == 0 {
        return Err(last_error());
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return Err(last_error());
    }
    let handle = Handle(handle);
    let mut text = vec![0u16; 32768];
    let mut size = text.len() as u32;
    unsafe {
        if QueryFullProcessImageNameW(handle.0, 0, text.as_mut_ptr(), &mut size) == 0 {
            return Err(last_error());
        }
    }
    let path = PathBuf::from(OsString::from_wide(&text[..size as usize]));
    if !path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"))
    {
        return Err(0x80070057u32 as i32);
    }
    let mut class = [0u16; 128];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
    let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
    if class != "Shell_TrayWnd" && class != "Shell_SecondaryTrayWnd" {
        return Err(0x80070057u32 as i32);
    }
    Ok((pid, thread))
}
/// Entry point expected by the existing Rust controller.
///
/// # Safety
/// `iid`/`out` must be valid COM input/output pointers; caller initializes COM.
#[no_mangle]
pub unsafe extern "system" fn InjectExplorerTAP(
    window: HWND,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    *out = ptr::null_mut();
    if iid.is_null() {
        return E_POINTER;
    }
    std::panic::catch_unwind(|| {
        let (pid, thread) = explorer_thread(window)?;
        if !transport::has_server_for_thread(pid, thread) {
            // The diagnostics window can disappear when Explorer rebuilds a
            // XAML tree while the Explorer process and thread remain alive.
            // Do not let the old successful bootstrap marker suppress the
            // replacement bootstrap forever.
            clear_started(thread);
            let ready = event(pid)?;
            let hook = SetWindowsHookExW(WH_CALLWNDPROC, Some(RustTapHook), module()?, thread);
            if hook.is_null() {
                return Err(last_error());
            }
            struct Hook(HHOOK);
            impl Drop for Hook {
                fn drop(&mut self) {
                    unsafe {
                        UnhookWindowsHookEx(self.0);
                    }
                }
            }
            let _hook = Hook(hook);
            if SendNotifyMessageW(window, WM_NULL, 0, 0) == 0 {
                return Err(last_error());
            }
            // The diagnostics bootstrap continues asynchronously after this
            // short wait. Returning promptly lets the controller keep the
            // primary taskbar responsive and retry the secondary thread.
            if WaitForSingleObject(ready.0, 2_000) != 0 {
                return Err(0x800705b4u32 as i32);
            }
        }
        transport::broadcast(
            pid,
            &transport::Request::new(transport::PROBE, ptr::null_mut()),
        )?;
        let proxy = crate::service::create(pid);
        let hr = ((*(*proxy).vtable).query_interface)(proxy, iid, out);
        ((*(*proxy).vtable).release)(proxy);
        check(hr)
    })
    .unwrap_or(Err(E_FAIL))
    .err()
    .unwrap_or(0)
}
