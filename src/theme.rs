//! Native dark menus/dialogs, with high-contrast accessibility taking priority.
//! Settings are read-only; preferred app mode only affects this process.
use std::{
    ffi::c_void,
    ptr,
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering},
        OnceLock,
    },
};
use windows_sys::Win32::{
    Foundation::{BOOL, HMODULE, HWND, LPARAM, WPARAM},
    Graphics::Gdi::{
        CreateSolidBrush, FillRect, SetBkColor, SetBkMode, SetTextColor, HBRUSH, HDC, OPAQUE,
        TRANSPARENT,
    },
    System::{
        LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
        Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    },
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::SetWindowTheme,
        WindowsAndMessaging::*,
    },
};
type PreferredMode = unsafe extern "system" fn(i32) -> i32;
type AllowWindow = unsafe extern "system" fn(HWND, bool) -> bool;
type FlushMenus = unsafe extern "system" fn();
struct Api {
    preferred: Option<PreferredMode>,
    allow: Option<AllowWindow>,
    flush: Option<FlushMenus>,
}
static API: OnceLock<Api> = OnceLock::new();
static DARK: AtomicBool = AtomicBool::new(false);
static MODE: AtomicI32 = AtomicI32::new(-1);
fn api() -> &'static Api {
    API.get_or_init(|| unsafe {
        // Ordinals are Windows 10 1903+ contracts, also present on Windows 11.
        // Gracefully keep native defaults if any entry point is unavailable.
        let module: HMODULE = LoadLibraryExW(
            crate::windows::wide("uxtheme.dll").as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if module.is_null() {
            return Api {
                preferred: None,
                allow: None,
                flush: None,
            };
        }
        Api {
            preferred: GetProcAddress(module, 135usize as *const u8).map(|p| {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, PreferredMode>(p)
            }),
            allow: GetProcAddress(module, 133usize as *const u8).map(|p| {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, AllowWindow>(p)
            }),
            flush: GetProcAddress(module, 136usize as *const u8).map(|p| {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, FlushMenus>(p)
            }),
        }
    })
}
pub fn refresh() {
    let mut light: u32 = 1;
    let mut length = 4;
    let mut high: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    high.cbSize = std::mem::size_of::<HIGHCONTRASTW>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            crate::windows::wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .as_ptr(),
            crate::windows::wide("SystemUsesLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&mut light as *mut u32).cast::<c_void>(),
            &mut length,
        );
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            high.cbSize,
            (&mut high as *mut HIGHCONTRASTW).cast(),
            0,
        );
    }
    let contrast = high.dwFlags & HCF_HIGHCONTRASTON != 0;
    let (dark, mode) = preference(light, contrast);
    DARK.store(dark, Ordering::Relaxed);
    if MODE.swap(mode, Ordering::Relaxed) != mode {
        unsafe {
            if let Some(preferred) = api().preferred {
                preferred(mode);
            }
            if let Some(flush) = api().flush {
                flush();
            }
        }
    }
}
pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}
fn background_brush(edit: bool) -> HBRUSH {
    static PANEL: OnceLock<usize> = OnceLock::new();
    static EDIT: OnceLock<usize> = OnceLock::new();
    let (cache, color) = if edit {
        (&EDIT, 0x303030)
    } else {
        (&PANEL, 0x202020)
    };
    *cache.get_or_init(|| unsafe { CreateSolidBrush(color) as usize }) as HBRUSH
}
pub fn apply_window(hwnd: HWND) -> bool {
    unsafe {
        let property = crate::windows::wide("TranslucentRust.Theme");
        let mode = MODE.load(Ordering::Relaxed);
        let marker = (mode + 1) as usize as *mut c_void;
        if GetPropW(hwnd, property.as_ptr()) == marker {
            return false;
        }
        // Store before SetWindowTheme: that API can synchronously send
        // WM_THEMECHANGED back to this window.
        if SetPropW(hwnd, property.as_ptr(), marker) == 0 {
            return false;
        }
        if let Some(allow) = api().allow {
            allow(hwnd, is_dark());
        }
        let class = crate::windows::wide(if is_dark() {
            "DarkMode_Explorer"
        } else {
            "Explorer"
        });
        SetWindowTheme(hwnd, class.as_ptr(), ptr::null());
    }
    true
}
fn preference(_system_light: u32, high_contrast: bool) -> (bool, i32) {
    let dark = !high_contrast;
    (
        dark,
        if high_contrast {
            0
        } else if dark {
            2
        } else {
            3
        },
    )
}
unsafe extern "system" fn child(hwnd: HWND, _: LPARAM) -> BOOL {
    apply_window(hwnd);
    1
}
pub fn apply_dialog(hwnd: HWND) {
    // SetWindowTheme/DwmSetWindowAttribute may send WM_THEMECHANGED.
    // Only update DWM/children on an actual mode transition; otherwise
    // a theme notification can feed back into an endless repaint loop.
    if !apply_window(hwnd) {
        return;
    }
    unsafe {
        // Classic dialogs can become transparent when the DWM immersive-dark
        // attribute is applied on some Windows 11 builds. Paint the client
        // area ourselves instead of exposing the window behind it.
        EnumChildWindows(hwnd, Some(child), 0);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, ptr::null(), 1);
    }
}
pub fn dialog_message(hwnd: HWND, message: u32, wp: WPARAM) -> Option<isize> {
    if matches!(message, WM_THEMECHANGED | WM_SETTINGCHANGE) {
        refresh();
        apply_dialog(hwnd);
    }
    if is_dark() && message == WM_ERASEBKGND {
        unsafe {
            let mut rect = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            FillRect(wp as HDC, &rect, background_brush(false));
        }
        return Some(1);
    }
    if is_dark()
        && matches!(
            message,
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT
        )
    {
        unsafe {
            let dc = wp as HDC;
            let background = if message == WM_CTLCOLOREDIT {
                0x303030
            } else {
                0x202020
            };
            SetTextColor(dc, 0xE8E8E8);
            SetBkColor(dc, background);
            SetBkMode(
                dc,
                if message == WM_CTLCOLORSTATIC {
                    TRANSPARENT
                } else {
                    OPAQUE
                } as i32,
            );
            return Some(background_brush(message == WM_CTLCOLOREDIT) as isize);
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_system_theme_without_overriding_high_contrast() {
        assert_eq!(preference(0, false), (true, 2));
        assert_eq!(preference(1, false), (true, 2));
        assert_eq!(preference(0, true), (false, 0));
    }
}
