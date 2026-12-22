//! ABI bridge to the unmodified GPLv3 ExplorerTAP 2026.4.
//! Interface layout: upstream ExplorerTAP/ITaskbarAppearanceService.idl.
use crate::config::{Appearance, Mode};
use std::{
    collections::HashMap,
    ffi::c_void,
    hash::{Hash, Hasher},
    ptr,
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::{FreeLibrary, GetLastError, HMODULE, HWND},
        Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE},
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            LibraryLoader::{
                GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            },
        },
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    },
};

#[repr(C)]
struct Service {
    vtable: *const Vtable,
}
#[repr(C)]
struct Vtable {
    query: unsafe extern "system" fn(*mut Service, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut Service) -> u32,
    release: unsafe extern "system" fn(*mut Service) -> u32,
    set: unsafe extern "system" fn(*mut Service, HWND, i32, u32) -> i32,
    blur: unsafe extern "system" fn(*mut Service, HWND, u32, f32) -> i32,
    normal: unsafe extern "system" fn(*mut Service, HWND) -> i32,
    border: unsafe extern "system" fn(*mut Service, HWND, i32) -> i32,
    restore: unsafe extern "system" fn(*mut Service) -> i32,
    watch: unsafe extern "system" fn(*mut Service, u32) -> i32,
    uninstall: unsafe extern "system" fn(*mut Service, *const u16) -> i32,
}
type Inject = unsafe extern "system" fn(HWND, *const GUID, *mut *mut c_void) -> i32;
const IID: GUID = GUID {
    data1: 0x5bcf9150,
    data2: 0xc28a,
    data3: 0x4ef2,
    data4: [0x91, 0x3c, 0x4c, 0x3e, 0xa2, 0xf5, 0xea, 0xd0],
};

pub struct Backend {
    // DLL remains loaded for the lifetime of its COM proxy registrations.
    _module: HMODULE,
    inject: Inject,
    service: *mut Service,
    explorer_pid: u32,
    applied: HashMap<isize, Applied>,
    _apartment: Apartment,
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
struct Applied {
    appearance: Appearance,
    /// The service may report S_OK before the visual tree has registered
    /// every secondary taskbar. Retry once after initial registration.
    verify_at: Option<Instant>,
}
impl Applied {
    fn needs_update(&self, appearance: &Appearance, now: Instant) -> bool {
        self.appearance != *appearance || self.verify_at.is_some_and(|deadline| now >= deadline)
    }
}
pub fn experimental() -> bool {
    option_env!("TRANSLUCENT_EXPERIMENTAL_RUST_TAP") == Some("1")
        || std::env::args_os().any(|a| a == "--experimental-rust-tap")
}
impl Backend {
    pub fn invalidate(&mut self) {
        self.applied.clear();
    }
    /// Reconnect to Explorer after its XAML tree was rebuilt. The process can
    /// keep the same PID while the taskbar visual tree and diagnostics service
    /// are replaced during monitor hot-plug/reconnect.
    pub fn resync(&mut self) {
        unsafe {
            self.disconnect();
        }
    }
    pub fn next_retry_ms(&self) -> Option<u32> {
        self.applied
            .values()
            .filter_map(|a| a.verify_at)
            .min()
            .map(|deadline| {
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .clamp(1, u32::MAX as u128) as u32
            })
    }
    pub fn load() -> Result<Self, String> {
        unsafe {
            let hr = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
            if hr < 0 {
                return Err(format!("CoInitializeEx: 0x{:08X}", hr as u32));
            }
            let apartment = Apartment;
            let experimental = experimental();
            let official = std::env::args_os().any(|a| a == "--official-tap");
            let filename = if official {
                "ExplorerTAP.dll"
            } else {
                "ExplorerTAP.Rust.dll"
            };
            let packaged_path = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name(filename);
            let dll = std::fs::read(&packaged_path)
                .map_err(|e| format!("{}: {e}", packaged_path.display()))?;
            // Explorer keeps the loaded module mapped. Never overwrite a
            // same-version cache file: a new release asset can contain a
            // corrected DLL while the old one is still loaded by Explorer.
            // A content-derived directory lets both revisions coexist. This
            // applies to the official backend too: replacing the bundled
            // ExplorerTAP.dll under the same "2026.4" label must not fail
            // because Explorer still has the previous file open.
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            dll.hash(&mut hasher);
            let digest = hasher.finish();
            let cache = if official {
                format!("native/2026.4/{digest:016x}/ExplorerTAP.dll")
            } else {
                format!(
                    "native/rust/{}/{digest:016x}/ExplorerTAP.Rust.dll",
                    env!("CARGO_PKG_VERSION")
                )
            };
            // Explorer pins this module. Keep the distribution directory free
            // so later builds can replace its DLL without killing Explorer.
            let path = crate::config::path(&cache);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            if std::fs::read(&path).ok().as_deref() != Some(dll.as_slice()) {
                std::fs::write(&path, &dll).map_err(|e| {
                    format!(
                        "{}: {e}. Restart Explorer if an older DLL is still in use.",
                        path.display()
                    )
                })?;
            }
            let wide: Vec<u16> = path
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let module = LoadLibraryExW(
                wide.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if module.is_null() {
                return Err(format!(
                    "Could not load {}: Windows error {}",
                    path.display(),
                    GetLastError()
                ));
            }
            let function = match GetProcAddress(module, c"InjectExplorerTAP".as_ptr().cast()) {
                Some(function) => function,
                None => {
                    FreeLibrary(module);
                    return Err("Selected TAP DLL does not export InjectExplorerTAP".into());
                }
            };
            crate::log(if experimental {
                "Backend selected: experimental Rust TAP (not production-validated)"
            } else if filename == "ExplorerTAP.Rust.dll" {
                "Backend selected: Rust TAP"
            } else {
                "Backend selected: official ExplorerTAP 2026.4"
            });
            Ok(Self {
                _module: module,
                inject: std::mem::transmute::<unsafe extern "system" fn() -> isize, Inject>(
                    function,
                ),
                service: ptr::null_mut(),
                explorer_pid: 0,
                applied: HashMap::new(),
                _apartment: apartment,
            })
        }
    }

    pub fn apply(&mut self, taskbars: &[HWND], appearances: &[Appearance]) -> Result<(), String> {
        if taskbars.len() != appearances.len() {
            return Err("Taskbar and appearance counts differ".into());
        }
        let Some(&primary) = taskbars.first() else {
            return Err("Explorer has not created its taskbar yet".into());
        };
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(primary, &mut pid);
            if pid != self.explorer_pid || self.service.is_null() {
                self.disconnect();
                let mut service = ptr::null_mut();
                let hr = (self.inject)(primary, &IID, &mut service);
                check(hr, "Initialize XAML Diagnostics")?;
                if service.is_null() {
                    return Err("ExplorerTAP returned a null service".into());
                }
                self.service = service.cast();
                self.explorer_pid = pid;
                if let Err(error) = check(
                    ((*(*self.service).vtable).watch)(self.service, std::process::id()),
                    "Register automatic restoration",
                ) {
                    self.disconnect();
                    return Err(error);
                }
            }
            // Each taskbar may run on a different Explorer UI thread. The
            // Rust TAP transport has one diagnostics server per thread.
            // Secondary bootstrap is best effort: it must never prevent the
            // primary taskbar from being applied while Explorer is starting.
            let mut secondary_ready = vec![true; taskbars.len()];
            for (index, &taskbar) in taskbars.iter().enumerate().skip(1) {
                let mut secondary = ptr::null_mut();
                let hr = (self.inject)(taskbar, &IID, &mut secondary);
                if hr < 0 || secondary.is_null() {
                    secondary_ready[index] = false;
                    continue;
                }
                if !secondary.is_null() {
                    ((*(*secondary.cast::<Service>()).vtable).release)(secondary.cast());
                }
            }
            let vt = &*(*self.service).vtable;
            self.applied
                .retain(|handle, _| taskbars.iter().any(|&hwnd| hwnd as isize == *handle));
            for (index, (&hwnd, appearance)) in taskbars.iter().zip(appearances).enumerate() {
                if !secondary_ready[index] {
                    self.applied.remove(&(hwnd as isize));
                    continue;
                }
                let now = Instant::now();
                if let Some(previous) = self.applied.get(&(hwnd as isize)) {
                    if !previous.needs_update(appearance, now) {
                        continue;
                    }
                }
                let first_application = !self.applied.contains_key(&(hwnd as isize));
                let color = appearance.abgr()?;
                let hr = set_appearance(self.service, hwnd, appearance, color);
                if let Err(e) = check(hr, "Set XAML brush") {
                    self.applied.remove(&(hwnd as isize));
                    if index == 0 {
                        self.disconnect();
                        return Err(e);
                    }
                    continue;
                }
                if let Err(e) = check(
                    (vt.border)(self.service, hwnd, appearance.show_line as i32),
                    "Set XAML border",
                ) {
                    self.applied.remove(&(hwnd as isize));
                    if index == 0 {
                        self.disconnect();
                        return Err(e);
                    }
                    continue;
                }
                // Changing XAML Fill alone doesn't repaint the host HWND.
                // The native WM_PAINT subclass clears its backing pixels to
                // alpha zero; schedule that paint on EVERY monitor, without
                // waiting for a maximized window to cause a shell repaint.
                let redraw = RedrawWindow(
                    hwnd,
                    ptr::null(),
                    ptr::null_mut(),
                    RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
                );
                if redraw == 0 {
                    crate::log(&format!(
                        "RedrawWindow failed: HWND={:X}, error={}",
                        hwnd as usize,
                        GetLastError()
                    ));
                }
                self.applied.insert(
                    hwnd as isize,
                    Applied {
                        appearance: appearance.clone(),
                        verify_at: first_application
                            .then(|| Instant::now() + Duration::from_secs(2)),
                    },
                );
            }
        }
        Ok(())
    }

    unsafe fn disconnect(&mut self) {
        self.applied.clear();
        if !self.service.is_null() {
            ((*(*self.service).vtable).release)(self.service);
            self.service = ptr::null_mut();
        }
    }
    pub fn restore(&mut self) {
        unsafe {
            if !self.service.is_null() {
                ((*(*self.service).vtable).restore)(self.service);
            }
        }
    }
}
unsafe fn set_appearance(
    service: *mut Service,
    hwnd: HWND,
    appearance: &Appearance,
    color: u32,
) -> i32 {
    let vt = &*(*service).vtable;
    match appearance.accent {
        Mode::Normal => (vt.normal)(service, hwnd),
        Mode::Blur => (vt.blur)(service, hwnd, color, appearance.blur_radius / 3.0),
        Mode::Acrylic => (vt.set)(service, hwnd, 0, color),
        Mode::Opaque => (vt.set)(service, hwnd, 1, color | 0xFF000000),
        Mode::Clear => (vt.set)(service, hwnd, 1, color),
    }
}
impl Drop for Backend {
    fn drop(&mut self) {
        self.restore();
        unsafe {
            self.disconnect();
        }
    }
}
fn check(hr: i32, operation: &str) -> Result<(), String> {
    if hr < 0 {
        Err(format!("{operation}: HRESULT 0x{:08X}", hr as u32))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_blur_is_not_recreated_every_tick() {
        let mut appearance = Appearance::default();
        appearance.select_mode(Mode::Blur);
        let applied = Applied {
            appearance: appearance.clone(),
            verify_at: None,
        };
        assert!(!applied.needs_update(&appearance, Instant::now() + Duration::from_secs(60)));
        appearance.blur_radius = 120.0;
        assert!(applied.needs_update(&appearance, Instant::now()));
    }
    #[test]
    fn secondary_bar_has_independent_first_application() {
        let mut cache = HashMap::new();
        cache.insert(
            1isize,
            Applied {
                appearance: Appearance::default(),
                verify_at: None,
            },
        );
        assert!(cache.contains_key(&1));
        assert!(!cache.contains_key(&2));
    }
    #[test]
    fn registration_retry_is_due_once_after_startup() {
        let appearance = Appearance::default();
        let now = Instant::now();
        let applied = Applied {
            appearance: appearance.clone(),
            verify_at: Some(now + Duration::from_secs(2)),
        };
        assert!(!applied.needs_update(&appearance, now));
        assert!(applied.needs_update(&appearance, now + Duration::from_secs(3)));
    }
}
