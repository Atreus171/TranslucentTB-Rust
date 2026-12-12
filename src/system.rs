use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr;
use windows_sys::Win32::System::Registry::*;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TASK: &str = r"\TranslucentRust";
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn scheduler(args: &[&str]) -> bool {
    Command::new("schtasks.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|output| output.status.success())
}
fn task_enabled() -> bool {
    scheduler(&["/Query", "/TN", TASK, "/FO", "CSV", "/NH"])
}
pub fn migrate_to_early_startup(enabled: bool) {
    if enabled && !task_enabled() {
        let _ = set_startup(true);
    }
}
fn remove_run_value() {
    unsafe {
        let mut key = ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            crate::windows::wide(RUN).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) == 0
        {
            let _ = RegDeleteValueW(key, crate::windows::wide("TranslucentRust").as_ptr());
            RegCloseKey(key);
        }
    }
}
pub fn startup_enabled() -> bool {
    if task_enabled() {
        return true;
    }
    unsafe {
        let mut key = ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            crate::windows::wide(RUN).as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return false;
        }
        let status = RegQueryValueExW(
            key,
            crate::windows::wide("TranslucentRust").as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        );
        RegCloseKey(key);
        status == 0
    }
}
pub fn set_startup(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_text = format!("\"{}\"", exe.display());
    if enabled {
        // ONLOGON tasks are scheduled at the beginning of the user's logon
        // session, ahead of the legacy HKCU\Run list. ExplorerTAP still waits
        // for Explorer's taskbar surfaces, so starting early is safe.
        if scheduler(&[
            "/Create", "/TN", TASK, "/SC", "ONLOGON", "/TR", &exe_text, "/RL", "LIMITED", "/F",
        ]) {
            remove_run_value();
            return Ok(());
        }
        // Keep compatibility with locked-down Windows installations where
        // Task Scheduler is unavailable.
    }
    unsafe {
        let result = if enabled {
            let text = crate::windows::wide(&exe_text);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                crate::windows::wide(RUN).as_ptr(),
                crate::windows::wide("TranslucentRust").as_ptr(),
                REG_SZ,
                text.as_ptr().cast(),
                (text.len() * 2) as u32,
            )
        } else {
            let _ = scheduler(&["/Delete", "/TN", TASK, "/F"]);
            let mut key = ptr::null_mut();
            let result = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                crate::windows::wide(RUN).as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut key,
            );
            if result != 0 {
                return Err(format!("Registry error {result}"));
            }
            let result = RegDeleteValueW(key, crate::windows::wide("TranslucentRust").as_ptr());
            RegCloseKey(key);
            result
        };
        if result == 0 {
            Ok(())
        } else {
            Err(format!("Registry error {result}"))
        }
    }
}
