use crate::config::{matches_window, Appearance, Config};
use std::ptr;
use std::{ffi::OsString, os::windows::ffi::OsStringExt};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, BOOL, ERROR_INSUFFICIENT_BUFFER, HWND, LPARAM},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        Gdi::{MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTONEAREST},
    },
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::HiDpi::GetDpiForWindow,
    UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, GetClassNameW, GetForegroundWindow, GetWindow,
        GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsIconic, IsWindowVisible, IsZoomed, GWL_EXSTYLE, GW_OWNER, WS_EX_TOOLWINDOW,
    },
};

pub fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
/// Win32 MAKEINTRESOURCEW: encoded integer resource ID, never dereferenced.
pub fn resource(id: u16) -> *const u16 {
    id as usize as *const u16
}
pub fn taskbars() -> Vec<HWND> {
    let mut bars: Vec<HWND> = vec![];
    unsafe {
        EnumWindows(
            Some(enumerate_taskbars),
            (&mut bars as *mut Vec<HWND>) as LPARAM,
        );
    }
    // Primary first only to establish the connection. All returned handles
    // receive their own brush, invalidation and cache entry.
    bars.sort_by_key(|&hwnd| class_name(hwnd) != "Shell_TrayWnd");
    bars
}

unsafe extern "system" fn enumerate_taskbars(hwnd: HWND, param: LPARAM) -> BOOL {
    if matches!(
        class_name(hwnd).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        let bars = &mut *(param as *mut Vec<HWND>);
        bars.push(hwnd);
    }
    1
}
pub fn class_name(hwnd: HWND) -> String {
    let mut class = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    String::from_utf16_lossy(&class[..n.max(0) as usize])
}

#[derive(Debug)]
pub struct Surface {
    handle: isize,
    xaml_host: isize,
    dpi: u32,
}
impl PartialEq for Surface {
    fn eq(&self, other: &Self) -> bool {
        // Identity and DPI are the only stable topology signals. Window bounds
        // change with auto-hide slides and window maximize, so comparing them
        // would discard the backend cache and reapply every brush needlessly.
        self.handle == other.handle && self.xaml_host == other.xaml_host && self.dpi == other.dpi
    }
}
pub fn surfaces(bars: &[HWND]) -> Vec<Surface> {
    bars.iter()
        .map(|&hwnd| unsafe {
            let host = FindWindowExW(
                hwnd,
                ptr::null_mut(),
                wide("Windows.UI.Composition.DesktopWindowContentBridge").as_ptr(),
                ptr::null(),
            );
            Surface {
                handle: hwnd as isize,
                xaml_host: host as isize,
                dpi: GetDpiForWindow(hwnd),
            }
        })
        .collect()
}
struct WindowInfo {
    handle: isize,
    monitor: isize,
    maximized: bool,
    process: String,
    class: String,
    title: String,
}
struct Snapshot<'a> {
    config: &'a Config,
    windows: Vec<WindowInfo>,
    needs_process_names: bool,
    title_needed: bool,
}

unsafe extern "system" fn enumerate(hwnd: HWND, param: LPARAM) -> BOOL {
    let snapshot = &mut *(param as *mut Snapshot<'_>);
    if !is_user_window(hwnd) {
        return 1;
    }
    let process = if snapshot.needs_process_names {
        process_name(hwnd)
    } else {
        String::new()
    };
    let class = class_name(hwnd);
    let title = if snapshot.title_needed {
        let mut text = vec![0u16; (GetWindowTextLengthW(hwnd).max(0) as usize + 1).min(65536)];
        let len = GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32);
        String::from_utf16_lossy(&text[..len.max(0) as usize])
    } else {
        String::new()
    };
    if snapshot
        .config
        .ignored_windows
        .iter()
        .any(|filter| filter.matches(&process, &class, &title))
    {
        return 1;
    }
    snapshot.windows.push(WindowInfo {
        handle: hwnd as isize,
        monitor: MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) as isize,
        maximized: IsZoomed(hwnd) != 0,
        process,
        class,
        title,
    });
    1
}
unsafe fn is_user_window(hwnd: HWND) -> bool {
    if IsWindowVisible(hwnd) == 0
        || IsIconic(hwnd) != 0
        || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        || !GetWindow(hwnd, GW_OWNER).is_null()
    {
        return false;
    }
    let mut cloaked: u32 = 0;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    ) >= 0
        && cloaked != 0
    {
        return false;
    }
    let mut class = [0u16; 256];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), 256);
    let name = String::from_utf16_lossy(&class[..n.max(0) as usize]);
    !matches!(
        name.as_str(),
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Progman"
            | "WorkerW"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
    )
}
pub fn process_name(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
        if ok == 0 && GetLastError() == ERROR_INSUFFICIENT_BUFFER {
            let mut long_path = vec![0u16; 32768];
            let mut length = long_path.len() as u32;
            let ok = QueryFullProcessImageNameW(process, 0, long_path.as_mut_ptr(), &mut length);
            CloseHandle(process);
            if ok == 0 {
                return String::new();
            }
            return std::path::PathBuf::from(OsString::from_wide(&long_path[..length as usize]))
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        CloseHandle(process);
        if ok == 0 {
            return String::new();
        }
        let path = std::path::PathBuf::from(OsString::from_wide(&path[..length as usize]));
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}
pub fn appearances(
    config: &Config,
    bars: &[HWND],
    shell: crate::shell_state::Status,
) -> Vec<Appearance> {
    // The common static-transparency path never enumerates desktop windows
    // and never opens any process handles.
    let foreground = if config.needs_windows() {
        (unsafe { GetForegroundWindow() }) as isize
    } else {
        0
    };
    let mut snapshot = Snapshot {
        config,
        windows: Vec::new(),
        needs_process_names: config.needs_process_names(),
        title_needed: config
            .process_rules
            .iter()
            .any(|r| r.window_title.is_some())
            || config
                .ignored_windows
                .iter()
                .any(|r| r.window_title.is_some()),
    };
    if config.needs_windows() {
        unsafe {
            EnumWindows(
                Some(enumerate),
                (&mut snapshot as *mut Snapshot<'_>) as LPARAM,
            );
        }
    }
    bars.iter()
        .map(|&bar| {
            let monitor: HMONITOR = unsafe { MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST) };
            resolve(
                config,
                monitor as isize,
                foreground,
                &snapshot.windows,
                shell,
            )
            .clone()
        })
        .collect()
}
fn resolve<'a>(
    config: &'a Config,
    monitor: isize,
    foreground: isize,
    windows: &[WindowInfo],
    shell: crate::shell_state::Status,
) -> &'a Appearance {
    if shell.battery_saver {
        if let Some(ref a) = config.battery_saver {
            return a;
        }
    }
    if shell.on_battery {
        if let Some(ref a) = config.on_battery {
            return a;
        }
    }
    if shell.task_view {
        if let Some(ref a) = config.task_view_opened {
            return a;
        }
    }
    if shell.start_monitor == Some(monitor) {
        if let Some(ref a) = config.start_opened {
            return a;
        }
    }
    if shell.search_monitor == Some(monitor) {
        if let Some(ref a) = config.search_opened {
            return a;
        }
    }
    let mut maximized = None;
    let mut foreground_window = None;
    for window in windows {
        if window.monitor == monitor && window.maximized && maximized.is_none() {
            maximized = Some(window);
        }
        if window.monitor == monitor && window.handle == foreground {
            foreground_window = Some(window);
        }
    }
    // A matching foreground rule has priority over dynamic window states.
    // Otherwise enabling `maximized_window` could hide a rule for the active
    // application whenever another maximized window existed on the monitor.
    if let Some(window) = foreground_window {
        if let Some(rule) = config.process_rules.iter().find(|rule| {
            matches_window(
                &rule.process_name,
                rule.window_class.as_deref(),
                rule.window_title.as_deref(),
                &window.process,
                &window.class,
                &window.title,
            )
        }) {
            return &rule.appearance;
        }
    }
    if let Some(window) = maximized {
        if let Some(rule) = config.process_rules.iter().find(|rule| {
            matches_window(
                &rule.process_name,
                rule.window_class.as_deref(),
                rule.window_title.as_deref(),
                &window.process,
                &window.class,
                &window.title,
            )
        }) {
            if let Some(ref a) = rule.inactive {
                return a;
            }
            return &rule.appearance;
        }
    }
    if maximized.is_some() {
        if let Some(ref a) = config.maximized_window {
            return a;
        }
    }
    if windows.iter().any(|w| w.monitor == monitor) {
        if let Some(ref a) = config.visible_window {
            return a;
        }
    }
    &config.desktop
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Mode, shell_state::Status};
    #[test]
    fn foreground_rule_does_not_leak_to_another_monitor() {
        let config = Config {
            process_rules: vec![crate::config::Rule {
                process_name: "example.exe".into(),
                appearance: Appearance {
                    accent: Mode::Opaque,
                    ..Appearance::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        let windows = vec![WindowInfo {
            handle: 1,
            monitor: 1,
            maximized: false,
            process: "example.exe".into(),
            class: String::new(),
            title: String::new(),
        }];
        assert_eq!(
            resolve(&config, 1, 1, &windows, Status::default()).accent,
            Mode::Opaque
        );
        assert_eq!(
            resolve(&config, 2, 1, &windows, Status::default()),
            &config.desktop
        );
    }
    #[test]
    fn state_is_resolved_independently_per_monitor() {
        let config = Config {
            maximized_window: Some(Appearance {
                accent: Mode::Acrylic,
                ..Appearance::default()
            }),
            ..Config::default()
        };
        let windows = vec![WindowInfo {
            handle: 5,
            monitor: 2,
            maximized: true,
            process: String::new(),
            class: String::new(),
            title: String::new(),
        }];
        assert_eq!(
            resolve(&config, 1, 5, &windows, Status::default()).accent,
            Mode::Clear
        );
        assert_eq!(
            resolve(&config, 2, 5, &windows, Status::default()).accent,
            Mode::Acrylic
        );
    }
    #[test]
    fn public_shell_state_overrides_window_state_on_its_monitor_only() {
        let config = Config {
            start_opened: Some(Appearance {
                accent: Mode::Opaque,
                ..Appearance::default()
            }),
            ..Config::default()
        };
        let status = Status {
            start_monitor: Some(2),
            ..Status::default()
        };
        assert_eq!(resolve(&config, 2, 0, &[], status).accent, Mode::Opaque);
        assert_eq!(resolve(&config, 1, 0, &[], status).accent, Mode::Clear);
    }
    #[test]
    fn static_default_does_not_need_process_enumeration() {
        assert!(!Config::default().needs_windows());
        assert!(!Config::default().needs_process_names());
    }
    #[test]
    fn inactive_rule_targets_the_highest_maximized_window() {
        let config = Config {
            maximized_window: Some(Appearance::default()),
            process_rules: vec![crate::config::Rule {
                process_name: "editor.exe".into(),
                inactive: Some(Appearance {
                    accent: Mode::Blur,
                    ..Appearance::default()
                }),
                ..crate::config::Rule::default()
            }],
            ..Config::default()
        };
        let windows = vec![WindowInfo {
            handle: 9,
            monitor: 1,
            maximized: true,
            process: "editor.exe".into(),
            class: String::new(),
            title: String::new(),
        }];
        assert_eq!(
            resolve(&config, 1, 7, &windows, Status::default()).accent,
            Mode::Blur
        );
    }
    #[test]
    fn foreground_rule_wins_over_another_maximized_window() {
        let config = Config {
            maximized_window: Some(Appearance {
                accent: Mode::Acrylic,
                ..Appearance::default()
            }),
            process_rules: vec![crate::config::Rule {
                process_name: "editor.exe".into(),
                appearance: Appearance {
                    accent: Mode::Opaque,
                    ..Appearance::default()
                },
                ..Default::default()
            }],
            ..Config::default()
        };
        let windows = vec![
            WindowInfo {
                handle: 7,
                monitor: 1,
                maximized: false,
                process: "editor.exe".into(),
                class: String::new(),
                title: String::new(),
            },
            WindowInfo {
                handle: 9,
                monitor: 1,
                maximized: true,
                process: "other.exe".into(),
                class: String::new(),
                title: String::new(),
            },
        ];
        assert_eq!(
            resolve(&config, 1, 7, &windows, Status::default()).accent,
            Mode::Opaque
        );
    }
    #[test]
    fn on_battery_is_independent_and_saver_takes_priority() {
        let config = Config {
            on_battery: Some(Appearance {
                accent: Mode::Opaque,
                ..Appearance::default()
            }),
            battery_saver: Some(Appearance {
                accent: Mode::Acrylic,
                ..Appearance::default()
            }),
            ..Config::default()
        };
        let battery = Status {
            on_battery: true,
            ..Status::default()
        };
        assert_eq!(resolve(&config, 1, 0, &[], battery).accent, Mode::Opaque);
        assert_eq!(
            resolve(
                &config,
                1,
                0,
                &[],
                Status {
                    battery_saver: true,
                    ..battery
                }
            )
            .accent,
            Mode::Acrylic
        );
        assert_eq!(
            resolve(&config, 1, 0, &[], Status::default()).accent,
            Mode::Clear
        );
    }
}
