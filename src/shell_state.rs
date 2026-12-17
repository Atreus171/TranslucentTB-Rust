//! Public Start visibility API; Search/Task View fallbacks are explicitly
//! experimental because their private Windows contracts are not stable.
use std::{ffi::c_void, ptr};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_APARTMENTTHREADED,
            },
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        },
        UI::WindowsAndMessaging::{FindWindowW, GetForegroundWindow, IsWindowVisible},
    },
};
#[repr(C)]
struct Visibility {
    vtable: *const VisibilityVtable,
}
#[repr(C)]
struct VisibilityVtable {
    query: unsafe extern "system" fn(*mut Visibility, *const GUID, *mut *mut c_void) -> i32,
    add: unsafe extern "system" fn(*mut Visibility) -> u32,
    release: unsafe extern "system" fn(*mut Visibility) -> u32,
    monitor: unsafe extern "system" fn(*mut Visibility, *mut c_void, *mut i32) -> i32,
    launcher: unsafe extern "system" fn(*mut Visibility, *mut i32) -> i32,
    advise: unsafe extern "system" fn(*mut Visibility, *mut c_void, *mut u32) -> i32,
    unadvise: unsafe extern "system" fn(*mut Visibility, u32) -> i32,
}
const CLSID: GUID = GUID {
    data1: 0x7e5fe3d9,
    data2: 0x985f,
    data3: 0x4908,
    data4: [0x91, 0xf9, 0xee, 0x19, 0xf9, 0xfd, 0x15, 0x14],
};
const IID: GUID = GUID {
    data1: 0x2246ea2d,
    data2: 0xcaea,
    data3: 0x4444,
    data4: [0xa3, 0xc4, 0x6d, 0xe8, 0x27, 0xe4, 0x43, 0x13],
};
#[derive(Default, Clone, Copy)]
pub struct Status {
    pub start_monitor: Option<isize>,
    pub search_monitor: Option<isize>,
    pub task_view: bool,
    pub on_battery: bool,
    pub battery_saver: bool,
}
pub struct ShellState {
    visibility: *mut Visibility,
    attempted: bool,
    start: crate::coordinator::Slot,
    search: crate::coordinator::Slot,
    find_in_start: crate::coordinator::Slot,
    task_view: crate::coordinator::Slot,
    _apartment: Option<Apartment>,
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
impl Default for ShellState {
    fn default() -> Self {
        let apartment = unsafe {
            (CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED as u32) >= 0)
                .then_some(Apartment)
        };
        Self {
            visibility: ptr::null_mut(),
            attempted: false,
            start: crate::coordinator::Slot::default(),
            search: crate::coordinator::Slot::default(),
            find_in_start: crate::coordinator::Slot::default(),
            task_view: crate::coordinator::Slot::default(),
            _apartment: apartment,
        }
    }
}
impl ShellState {
    fn public_start_visible(&mut self) -> Option<bool> {
        unsafe {
            if !self.attempted {
                self.attempted = true;
                let mut value = ptr::null_mut();
                let hr = CoCreateInstance(
                    &CLSID,
                    ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID,
                    &mut value,
                );
                if hr >= 0 {
                    self.visibility = value.cast();
                } else {
                    crate::log(&format!(
                        "IAppVisibility unavailable: HRESULT 0x{:08X}",
                        hr as u32
                    ));
                }
            }
            if self.visibility.is_null() {
                return None;
            }
            let mut visible = 0;
            let hr = ((*(*self.visibility).vtable).launcher)(self.visibility, &mut visible);
            (hr >= 0).then_some(visible != 0)
        }
    }
    pub fn status(&mut self, config: &crate::config::Config) -> Status {
        let mut status = Status::default();
        let shell_enabled = config.start_opened.is_some()
            || config.search_opened.is_some()
            || config.task_view_opened.is_some();
        let foreground = if shell_enabled {
            unsafe { GetForegroundWindow() }
        } else {
            ptr::null_mut()
        };
        let monitor = if shell_enabled {
            (unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) }) as isize
        } else {
            0
        };
        let start_visible = if config.start_opened.is_some() || config.search_opened.is_some() {
            self.start
                .visible(2)
                .or_else(|| self.public_start_visible())
        } else {
            self.start = crate::coordinator::Slot::default();
            None
        };
        if config.start_opened.is_some() && start_visible == Some(true) {
            status.start_monitor = Some(monitor);
        }
        if config.search_opened.is_some() {
            let search = self.search.visible(1);
            let find = self.find_in_start.visible(25);
            let visible = match (search, find) {
                (Some(a), Some(b)) => Some(a || b),
                (Some(a), None) | (None, Some(a)) => Some(a),
                _ => None,
            };
            if start_visible != Some(true) {
                if visible == Some(true) {
                    status.search_monitor = Some(monitor);
                } else if visible.is_none() {
                    let process = crate::windows::process_name(foreground);
                    if ["SearchHost.exe", "SearchApp.exe", "SearchUI.exe"]
                        .iter()
                        .any(|name| process.eq_ignore_ascii_case(name))
                    {
                        status.search_monitor = Some(monitor);
                    }
                }
            }
        } else {
            self.search = crate::coordinator::Slot::default();
            self.find_in_start = crate::coordinator::Slot::default();
        }
        if config.task_view_opened.is_some() {
            status.task_view = self.task_view.visible(3).unwrap_or_else(|| {
                let hwnd: HWND = unsafe {
                    FindWindowW(
                        crate::windows::wide("MultitaskingViewFrame").as_ptr(),
                        ptr::null(),
                    )
                };
                !hwnd.is_null() && unsafe { IsWindowVisible(hwnd) } != 0
            });
        } else {
            self.task_view = crate::coordinator::Slot::default();
        }
        if config.battery_saver.is_some() || config.on_battery.is_some() {
            let mut power: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
            if unsafe { GetSystemPowerStatus(&mut power) } != 0 {
                status.on_battery = is_on_battery(power.ACLineStatus, power.BatteryFlag);
                status.battery_saver = power.SystemStatusFlag == 1;
            }
            status.battery_saver |= crate::runtime::energy_saver_active();
        }
        status
    }
}
pub fn is_on_battery(ac_status: u8, battery_flag: u8) -> bool {
    ac_status == 0 && battery_flag != 255 && battery_flag & 128 == 0
}
impl Drop for ShellState {
    fn drop(&mut self) {
        if !self.visibility.is_null() {
            unsafe {
                ((*(*self.visibility).vtable).release)(self.visibility);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unplugged_and_saver_are_distinct() {
        assert!(is_on_battery(0, 1));
        assert!(is_on_battery(0, 2));
        assert!(!is_on_battery(1, 8));
        assert!(!is_on_battery(255, 1));
        assert!(!is_on_battery(0, 128));
        assert!(!is_on_battery(0, 255));
    }
}
