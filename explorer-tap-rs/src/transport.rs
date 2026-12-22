//! Fixed-size, versioned WM_COPYDATA transport.
//! Windows marshals the byte buffer; no COM/XAML pointer crosses a process.
use std::{mem::size_of, ptr};
use windows_sys::Win32::{
    Foundation::{GetLastError, BOOL, HWND, LPARAM},
    System::DataExchange::COPYDATASTRUCT,
    UI::WindowsAndMessaging::*,
};

// Bump the transport identity when the in-process implementation changes.
// This prevents a new controller from sending requests to an older DLL that
// is still mapped inside Explorer.
pub(crate) const SERVER_CLASS: &str =
    concat!("TranslucentRust.TAP.", env!("CARGO_PKG_VERSION"), ".3");
pub(crate) const MAGIC: usize = 0x54544252;
pub(crate) const SET: u32 = 1;
pub(crate) const BLUR: u32 = 2;
pub(crate) const NORMAL: u32 = 3;
pub(crate) const BORDER: u32 = 4;
pub(crate) const RESTORE: u32 = 5;
pub(crate) const WATCH: u32 = 6;
pub(crate) const PROBE: u32 = 7;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Request {
    pub version: u32,
    pub operation: u32,
    pub taskbar: u64,
    pub color: u32,
    pub value: u32,
    pub amount: f32,
    pub reserved: u32,
}
impl Request {
    pub(crate) fn new(operation: u32, taskbar: HWND) -> Self {
        Self {
            version: 1,
            operation,
            taskbar: taskbar as usize as u64,
            ..Self::default()
        }
    }
}
struct Search {
    pid: u32,
    windows: Vec<HWND>,
}
unsafe extern "system" fn enumerate(window: HWND, param: LPARAM) -> BOOL {
    let search = &mut *(param as *mut Search);
    let mut pid = 0;
    GetWindowThreadProcessId(window, &mut pid);
    if pid != search.pid {
        return 1;
    }
    let mut class = [0u16; 128];
    let len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
    let expected = SERVER_CLASS;
    if class[..len.max(0) as usize]
        .iter()
        .copied()
        .eq(expected.encode_utf16())
    {
        search.windows.push(window);
    }
    1
}
pub(crate) fn servers(pid: u32) -> Vec<HWND> {
    let mut search = Search {
        pid,
        windows: vec![],
    };
    unsafe {
        EnumWindows(Some(enumerate), &mut search as *mut Search as LPARAM);
    }
    search.windows
}
pub(crate) fn has_server_for_thread(pid: u32, thread: u32) -> bool {
    servers(pid)
        .into_iter()
        .any(|window| unsafe { GetWindowThreadProcessId(window, ptr::null_mut()) == thread })
}
pub(crate) fn send(window: HWND, request: &Request) -> Result<(), i32> {
    let data = COPYDATASTRUCT {
        dwData: MAGIC,
        cbData: size_of::<Request>() as u32,
        lpData: (request as *const Request).cast_mut().cast(),
    };
    let mut result = 0;
    unsafe {
        let ok = SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            0,
            &data as *const _ as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            3_000,
            &mut result,
        );
        if ok == 0 {
            let error = GetLastError();
            return Err(if error == 0 {
                0x800705b4u32 as i32
            } else {
                (0x80070000 | (error & 0xffff)) as i32
            });
        }
    }
    crate::com::check(result as u32 as i32)
}
pub(crate) fn broadcast(pid: u32, request: &Request) -> Result<(), i32> {
    let windows = servers(pid);
    if windows.is_empty() {
        return Err(0x800401e3u32 as i32);
    }
    for window in windows {
        send(window, request)?;
    }
    Ok(())
}
pub(crate) fn send_for_taskbar(pid: u32, request: &Request) -> Result<(), i32> {
    let taskbar = request.taskbar as usize as HWND;
    let mut owner = 0;
    let thread = unsafe { GetWindowThreadProcessId(taskbar, &mut owner) };
    if thread == 0 || owner != pid {
        return Err(0x80070057u32 as i32);
    }
    for window in servers(pid) {
        if unsafe { GetWindowThreadProcessId(window, ptr::null_mut()) } == thread {
            return send(window, request);
        }
    }
    Err(0x8000000au32 as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_layout_is_pointer_free_and_fixed_size() {
        assert_eq!(size_of::<Request>(), 32);
        assert_eq!(std::mem::offset_of!(Request, taskbar), 8);
        assert_eq!(Request::new(PROBE, ptr::null_mut()).version, 1);
    }
}
