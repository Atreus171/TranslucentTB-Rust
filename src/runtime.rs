//! One native Win32 STA message loop; no UI framework, render loop or worker.
use std::{
    cell::RefCell,
    collections::VecDeque,
    ptr,
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
};
use windows_sys::Win32::{
    Foundation::{
        HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, WAIT_FAILED, WAIT_OBJECT_0,
        WPARAM,
    },
    Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Power::{
            RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
            POWERBROADCAST_SETTING,
        },
    },
    UI::{
        Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
        Shell::{
            Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO,
            NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        },
        WindowsAndMessaging::*,
    },
};
pub const STATE: u32 = 1;
pub const TOPOLOGY: u32 = 2;
pub const TRAY: u32 = 4;
pub const RESYNC: u32 = 8;
pub const CONFIG: u32 = 16;
const CALLBACK: u32 = WM_APP + 1;
const WAKE: u32 = WM_APP + 2;
const GUARD: usize = 1;
const DEBOUNCE: usize = 2;
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static MENU: AtomicIsize = AtomicIsize::new(0);
static DIRTY: AtomicU32 = AtomicU32::new(0);
static PENDING_DIRTY: AtomicU32 = AtomicU32::new(0);
static DYNAMIC: AtomicBool = AtomicBool::new(false);
static TIMER_PENDING: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static ENERGY_SAVER: AtomicU32 = AtomicU32::new(u32::MAX);
const ENERGY_GUID: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0x550e8400,
    data2: 0xe29b,
    data3: 0x41d4,
    data4: [0xa7, 0x16, 0x44, 0x66, 0x55, 0x44, 0, 0],
};
const BATTERY_GUID: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0xe00958c0,
    data2: 0xc213,
    data3: 0x4ace,
    data4: [0xac, 0x77, 0xfe, 0xcc, 0xed, 0x2e, 0xee, 0xa5],
};
const AC_SOURCE_GUID: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0x5d3e9a59,
    data2: 0xe9d5,
    data3: 0x4b00,
    data4: [0xa6, 0xbd, 0xff, 0x34, 0xff, 0x51, 0x65, 0x48],
};
pub fn energy_saver_active() -> bool {
    let state = ENERGY_SAVER.load(Ordering::Relaxed);
    state != u32::MAX && state != 0
}
thread_local! {
    static COMMANDS: RefCell<VecDeque<u16>> = const { RefCell::new(VecDeque::new()) };
    static BARS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}
pub fn set_bars(bars: &[HWND]) {
    BARS.with(|v| {
        *v.borrow_mut() = bars.iter().map(|h| *h as isize).collect();
    });
}
pub fn dynamic(enabled: bool) {
    DYNAMIC.store(enabled, Ordering::Relaxed);
}
pub fn take_command() -> Option<u16> {
    COMMANDS.with(|q| q.borrow_mut().pop_front())
}
pub fn take_dirty() -> u32 {
    DIRTY.swap(0, Ordering::Relaxed)
}
pub fn request(flags: u32) {
    DIRTY.fetch_or(flags, Ordering::Relaxed);
    unsafe {
        let window = WINDOW.load(Ordering::Relaxed) as HWND;
        if !window.is_null() {
            PostMessageW(window, WAKE, 0, 0);
        }
    }
}
fn debounce(flags: u32) {
    let window = WINDOW.load(Ordering::Relaxed) as HWND;
    if window.is_null() {
        DIRTY.fetch_or(flags, Ordering::Relaxed);
        return;
    }
    PENDING_DIRTY.fetch_or(flags, Ordering::Relaxed);
    if !TIMER_PENDING.swap(true, Ordering::Relaxed) {
        unsafe {
            SetTimer(window, DEBOUNCE, 35, None);
        }
    }
}
unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if hwnd.is_null()
        || hwnd as isize == WINDOW.load(Ordering::Relaxed)
        || object != 0
        || child != 0
    {
        return;
    }
    if event == EVENT_OBJECT_CREATE {
        let class = crate::windows::class_name(hwnd);
        if matches!(
            class.as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Composition.DesktopWindowContentBridge"
        ) {
            debounce(TOPOLOGY | STATE | RESYNC);
            return;
        }
    } else if event == EVENT_OBJECT_DESTROY
        && BARS.with(|bars| bars.borrow().contains(&(hwnd as isize)))
    {
        debounce(TOPOLOGY | STATE | RESYNC);
        return;
    }
    if DYNAMIC.load(Ordering::Relaxed) {
        debounce(STATE);
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == TASKBAR_CREATED.load(Ordering::Relaxed) && msg != 0 {
        request(TRAY | TOPOLOGY | STATE);
        return 0;
    }
    match msg {
        CALLBACK => {
            if matches!(lp as u32, WM_RBUTTONUP | WM_LBUTTONUP | WM_CONTEXTMENU) {
                let menu = MENU.load(Ordering::Relaxed) as HMENU;
                if !menu.is_null() {
                    let mut point: POINT = std::mem::zeroed();
                    GetCursorPos(&mut point);
                    SetForegroundWindow(hwnd);
                    let command = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        point.x,
                        point.y,
                        0,
                        hwnd,
                        ptr::null(),
                    );
                    if command != 0 {
                        COMMANDS.with(|q| q.borrow_mut().push_back(command as u16));
                    }
                    PostMessageW(hwnd, WM_NULL, 0, 0);
                }
            }
            0
        }
        WM_TIMER => {
            if wp == 5 {
                KillTimer(hwnd, 5);
                request(CONFIG);
            }
            if wp == GUARD {
                request(TOPOLOGY | STATE);
            }
            if wp == DEBOUNCE {
                KillTimer(hwnd, DEBOUNCE);
                TIMER_PENDING.store(false, Ordering::Relaxed);
                DIRTY.fetch_or(PENDING_DIRTY.swap(0, Ordering::Relaxed), Ordering::Relaxed);
            }
            if wp == 3 {
                KillTimer(hwnd, 3);
                request(TOPOLOGY | STATE);
            }
            if wp == 4 {
                KillTimer(hwnd, 4);
                COMMANDS.with(|q| q.borrow_mut().push_back(1));
            }
            0
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            if msg == WM_SETTINGCHANGE {
                crate::theme::refresh();
                crate::theme::apply_window(hwnd);
            }
            debounce(TOPOLOGY | STATE | RESYNC);
            0
        }
        WM_DEVICECHANGE => {
            // A newly connected monitor can create its taskbar after the
            // display-change message. Re-enumerate bars immediately instead
            // of waiting for the periodic watchdog.
            debounce(TOPOLOGY | STATE | RESYNC);
            1
        }
        WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED => {
            if msg == WM_THEMECHANGED {
                crate::theme::refresh();
                crate::theme::apply_window(hwnd);
            }
            debounce(TOPOLOGY | STATE | RESYNC);
            0
        }
        WM_POWERBROADCAST => {
            if matches!(wp as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) {
                debounce(TOPOLOGY | STATE | RESYNC);
            }
            if wp as u32 == PBT_POWERSETTINGCHANGE && lp != 0 {
                let setting = &*(lp as *const POWERBROADCAST_SETTING);
                if setting.DataLength == 4
                    && setting.PowerSetting.data1 == ENERGY_GUID.data1
                    && setting.PowerSetting.data2 == ENERGY_GUID.data2
                    && setting.PowerSetting.data3 == ENERGY_GUID.data3
                    && setting.PowerSetting.data4 == ENERGY_GUID.data4
                {
                    ENERGY_SAVER.store(
                        ptr::read_unaligned(setting.Data.as_ptr().cast::<u32>()),
                        Ordering::Relaxed,
                    );
                }
            }
            debounce(STATE);
            1
        }
        WM_CLOSE => {
            COMMANDS.with(|q| q.borrow_mut().push_back(1));
            PostMessageW(hwnd, WM_NULL, 0, 0);
            0
        }
        WM_CANCELMODE => {
            EndMenu();
            0
        }
        WM_COMMAND => {
            COMMANDS.with(|q| q.borrow_mut().push_back(wp as u16));
            PostMessageW(hwnd, WM_NULL, 0, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
pub struct Runtime {
    pub hwnd: HWND,
    tray: NOTIFYICONDATAW,
    hooks: Vec<HWINEVENTHOOK>,
    power: Vec<HPOWERNOTIFY>,
    file_watch: Option<HANDLE>,
}
impl Runtime {
    pub fn new() -> Result<Self, String> {
        crate::theme::refresh();
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let class = crate::windows::wide("TranslucentRust.Native.0.2");
            let icon = LoadImageW(
                instance,
                crate::windows::resource(1),
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            ) as HICON;
            if icon.is_null() {
                return Err("Embedded icon could not be loaded".into());
            }
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(window_proc);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr();
            wc.hIcon = icon;
            if RegisterClassW(&wc) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                class.as_ptr(),
                crate::windows::wide("Translucent Rust").as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
            if hwnd.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            WINDOW.store(hwnd as isize, Ordering::Relaxed);
            crate::theme::apply_window(hwnd);
            TASKBAR_CREATED.store(
                RegisterWindowMessageW(crate::windows::wide("TaskbarCreated").as_ptr()),
                Ordering::Relaxed,
            );
            let mut tray: NOTIFYICONDATAW = std::mem::zeroed();
            tray.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            tray.hWnd = hwnd;
            tray.uID = 1;
            tray.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            tray.uCallbackMessage = CALLBACK;
            tray.hIcon = icon;
            let tip = crate::windows::wide("Translucent Rust");
            tray.szTip[..tip.len()].copy_from_slice(&tip);
            // Shell may not yet be ready; the watchdog retries.
            Shell_NotifyIconW(NIM_ADD, &tray);
            // Keep a short topology safety net in addition to WinEvent and
            // display notifications. Some Explorer/taskbar transitions do
            // not emit a notification visible to an out-of-context hook.
            SetTimer(hwnd, GUARD, 1_000, None);
            let power = [&BATTERY_GUID, &ENERGY_GUID, &AC_SOURCE_GUID]
                .into_iter()
                .map(|guid| {
                    RegisterPowerSettingNotification(hwnd, guid, DEVICE_NOTIFY_WINDOW_HANDLE)
                })
                .filter(|handle| *handle != 0)
                .collect();
            let ranges = [
                (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE),
                (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
                (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            ];
            let mut hooks = vec![];
            for (min, max) in ranges {
                let hook = SetWinEventHook(
                    min,
                    max,
                    ptr::null_mut(),
                    Some(on_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
                if !hook.is_null() {
                    hooks.push(hook);
                }
            }
            if hooks.len() != ranges.len() {
                crate::log("Some WinEvent hooks unavailable; 1s recovery watchdog remains active");
            }
            request(TOPOLOGY | STATE);
            let directory = crate::config::path("");
            let watch = FindFirstChangeNotificationW(
                crate::windows::wide(&directory.to_string_lossy()).as_ptr(),
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
            );
            let file_watch = (watch != INVALID_HANDLE_VALUE && !watch.is_null()).then_some(watch);
            if file_watch.is_none() {
                crate::log("Settings directory watch unavailable; manual Reload remains available");
            }
            Ok(Self {
                hwnd,
                tray,
                hooks,
                power,
                file_watch,
            })
        }
    }
    pub fn menu(&self, menu: HMENU) {
        MENU.store(menu as isize, Ordering::Relaxed);
    }
    pub fn readd_tray(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.tray);
        }
    }
    pub fn notify(title: &str, text: &str, error: bool) -> bool {
        let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
        if hwnd.is_null() {
            return false;
        }
        unsafe {
            let mut data: NOTIFYICONDATAW = std::mem::zeroed();
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_INFO;
            data.dwInfoFlags = if error { NIIF_ERROR } else { NIIF_INFO };
            let title = crate::windows::wide(title);
            let text = crate::windows::wide(text);
            let title_len = title
                .len()
                .saturating_sub(1)
                .min(data.szInfoTitle.len() - 1);
            let text_len = text.len().saturating_sub(1).min(data.szInfo.len() - 1);
            data.szInfoTitle[..title_len].copy_from_slice(&title[..title_len]);
            data.szInfo[..text_len].copy_from_slice(&text[..text_len]);
            Shell_NotifyIconW(NIM_MODIFY, &data) != 0
        }
    }
    pub fn retry_in(&self, ms: u32) {
        unsafe {
            SetTimer(self.hwnd, 3, ms, None);
        }
    }
    pub fn exit_in(&self, ms: u32) {
        unsafe {
            SetTimer(self.hwnd, 4, ms, None);
        }
    }
    pub fn pump(&mut self) -> Result<bool, String> {
        unsafe {
            let handles = [self.file_watch.unwrap_or(ptr::null_mut())];
            let count = u32::from(self.file_watch.is_some());
            let result = MsgWaitForMultipleObjectsEx(
                count,
                handles.as_ptr(),
                u32::MAX,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if result == WAIT_FAILED {
                return Err(std::io::Error::last_os_error().to_string());
            }
            if count != 0 && result == WAIT_OBJECT_0 {
                if FindNextChangeNotification(handles[0]) == 0 {
                    FindCloseChangeNotification(handles[0]);
                    self.file_watch = None;
                    crate::log("Settings watch lost; manual Reload remains available");
                }
                SetTimer(self.hwnd, 5, 200, None);
                return Ok(true);
            }
            let mut msg: MSG = std::mem::zeroed();
            let ret = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
            if ret == -1 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            if ret == 0 {
                return Ok(false);
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            Ok(true)
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            MENU.store(0, Ordering::Relaxed);
            if let Some(handle) = self.file_watch {
                FindCloseChangeNotification(handle);
            }
            for hook in &self.hooks {
                UnhookWinEvent(*hook);
            }
            for notification in &self.power {
                UnregisterPowerSettingNotification(*notification);
            }
            Shell_NotifyIconW(NIM_DELETE, &self.tray);
            KillTimer(self.hwnd, GUARD);
            DestroyWindow(self.hwnd);
            WINDOW.store(0, Ordering::Relaxed);
        }
    }
}
