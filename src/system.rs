use std::process::Command;
use std::ptr;
use std::{
    ffi::c_void,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::Path,
};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Registry::*;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = "Atreus171/TranslucentTB-Rust";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TASK: &str = r"\TranslucentRust";
const CREATE_NO_WINDOW: u32 = 0x08000000;
// Win32 error codes returned when a registry value or key is already absent.
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_PATH_NOT_FOUND: u32 = 3;

type RawHandle = *mut c_void;
type RawHwnd = *mut c_void;
#[repr(C)]
struct StartupInfo {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_count_chars: u32,
    y_count_chars: u32,
    fill_attribute: u32,
    flags: u32,
    show_window: u16,
    reserved2: u16,
    reserved2_ptr: *mut u8,
    stdin: RawHandle,
    stdout: RawHandle,
    stderr: RawHandle,
}
#[repr(C)]
struct ProcessInfo {
    process: RawHandle,
    thread: RawHandle,
    process_id: u32,
    thread_id: u32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetShellWindow() -> RawHwnd;
    fn GetWindowThreadProcessId(window: RawHwnd, process_id: *mut u32) -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> RawHandle;
    fn CloseHandle(handle: RawHandle) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: RawHandle, access: u32, token: *mut RawHandle) -> i32;
    fn DuplicateTokenEx(
        existing_token: RawHandle,
        access: u32,
        attributes: *mut c_void,
        impersonation_level: u32,
        token_type: u32,
        new_token: *mut RawHandle,
    ) -> i32;
    fn CreateProcessAsUserW(
        token: RawHandle,
        application_name: *const u16,
        command_line: *mut u16,
        process_attributes: *mut c_void,
        thread_attributes: *mut c_void,
        inherit_handles: i32,
        creation_flags: u32,
        environment: *mut c_void,
        current_directory: *const u16,
        startup_info: *mut StartupInfo,
        process_info: *mut ProcessInfo,
    ) -> i32;
    fn CreateProcessWithTokenW(
        token: RawHandle,
        logon_flags: u32,
        application_name: *const u16,
        command_line: *mut u16,
        creation_flags: u32,
        environment: *mut c_void,
        current_directory: *const u16,
        startup_info: *mut StartupInfo,
        process_info: *mut ProcessInfo,
    ) -> i32;
}

/// Starts an executable with the interactive Explorer user's token. This is
/// used by the elevated updater so the relaunched app does not inherit UAC.
pub fn launch_unelevated(exe: &Path) -> Result<(), String> {
    unsafe {
        let shell = GetShellWindow();
        if shell.is_null() {
            return Err("Explorer shell window not found".into());
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(shell, &mut pid) == 0 {
            return Err(format!("Could not identify Explorer: {}", GetLastError()));
        }
        let explorer = OpenProcess(0x1000, 0, pid);
        if explorer.is_null() {
            return Err(format!("Could not open Explorer: {}", GetLastError()));
        }
        let mut source_token = ptr::null_mut();
        let opened = OpenProcessToken(explorer, 0x0001 | 0x0002 | 0x0008, &mut source_token) != 0;
        CloseHandle(explorer);
        if !opened {
            return Err(format!("Could not open Explorer token: {}", GetLastError()));
        }
        let mut token = ptr::null_mut();
        let duplicated = DuplicateTokenEx(
            source_token,
            0x02000000 | 0x0001 | 0x0002 | 0x0008,
            ptr::null_mut(),
            2,
            1,
            &mut token,
        ) != 0;
        CloseHandle(source_token);
        if !duplicated {
            return Err(format!(
                "Could not duplicate Explorer token: {}",
                GetLastError()
            ));
        }
        let application: Vec<u16> = exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let directory = exe.parent().unwrap_or_else(|| Path::new("."));
        let directory: Vec<u16> = directory
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut startup: StartupInfo = std::mem::zeroed();
        startup.cb = std::mem::size_of::<StartupInfo>() as u32;
        let mut info: ProcessInfo = std::mem::zeroed();
        let flags = 0x00000400 | CREATE_NO_WINDOW;
        let mut created = CreateProcessAsUserW(
            token,
            application.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            flags,
            ptr::null_mut(),
            directory.as_ptr(),
            &mut startup,
            &mut info,
        ) != 0;
        if !created {
            created = CreateProcessWithTokenW(
                token,
                0,
                application.as_ptr(),
                ptr::null_mut(),
                flags,
                ptr::null_mut(),
                directory.as_ptr(),
                &mut startup,
                &mut info,
            ) != 0;
        }
        let error = GetLastError();
        CloseHandle(token);
        if !created {
            return Err(format!("Could not launch unelevated app: {error}"));
        }
        CloseHandle(info.thread);
        CloseHandle(info.process);
        Ok(())
    }
}

/// Removing a startup entry that does not exist is a success, not an error.
fn registry_missing(result: u32) -> bool {
    result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND
}

/// Previous updater/installer runs leave per-process directories in %TEMP%.
/// Remove them once they are old enough that no updater can still be using
/// them, so repeated updates do not accumulate several megabytes each.
fn cleanup_stale_temp() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let directory = name.starts_with("TranslucentRust-update-")
            || name.starts_with("TranslucentRust-setup-");
        let launcher = name.starts_with("TranslucentRust-launch-") && name.ends_with(".cmd");
        if !directory && !launcher {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > std::time::Duration::from_secs(3600));
        if !stale {
            continue;
        }
        if directory {
            let _ = std::fs::remove_dir_all(entry.path());
        } else {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub enum UpdateResult {
    UpToDate(String),
    Started(String),
}

pub fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(exe)
        .arg("--restart")
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not restart application: {e}"))
}

fn version(value: &str) -> Option<(u32, u32, u32)> {
    let value = value.trim();
    let value = value.strip_prefix('v').unwrap_or(value);
    let mut parts = value.split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next().unwrap_or("0").parse().ok()?,
    );
    if parts.next().is_some() {
        None
    } else {
        Some(version)
    }
}

fn download(url: &str, destination: &std::path::Path) -> Result<(), String> {
    let output = Command::new("curl.exe")
        .args([
            "-fL",
            "--retry",
            "4",
            "--retry-delay",
            "2",
            "--connect-timeout",
            "20",
            "--max-time",
            "300",
            "-H",
            "User-Agent: Translucent-TB-Rust",
            "-o",
            &destination.to_string_lossy(),
            url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("curl.exe: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if detail.is_empty() {
            Err(format!("Download failed with status {}", output.status))
        } else {
            Err(format!(
                "Download failed with status {}: {detail}",
                output.status
            ))
        }
    }
}

pub fn update() -> Result<UpdateResult, String> {
    cleanup_stale_temp();
    // Do not use api.github.com here: unauthenticated API requests are
    // rate-limited globally. The public releases/latest redirect is stable
    // and also works on Windows installations without credentials.
    let latest_url = format!(
        "https://github.com/{REPOSITORY}/releases/latest?cache={}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    );
    let output = Command::new("curl.exe")
        .args([
            "-fLsS",
            "--retry",
            "4",
            "--retry-delay",
            "2",
            "--connect-timeout",
            "20",
            "--max-time",
            "60",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            &latest_url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("curl.exe: {e}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if detail.is_empty() {
            return Err(format!("GitHub returned status {}", output.status));
        }
        return Err(format!(
            "GitHub returned status {}: {detail}",
            output.status
        ));
    }
    let effective_url = String::from_utf8_lossy(&output.stdout);
    let tag = effective_url
        .trim()
        .rsplit('/')
        .next()
        .filter(|tag| !tag.is_empty())
        .ok_or("GitHub release redirect has no tag")?;
    let latest = version(tag).ok_or("Invalid release version")?;
    if latest <= version(VERSION).ok_or("Invalid current version")? {
        return Ok(UpdateResult::UpToDate(tag.to_string()));
    }
    let architecture = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "x64",
    };
    let asset_name = format!("TranslucentRust-Windows10-11-{architecture}.zip");
    // Pin the download to the release we actually compared, not a moving
    // "latest" redirect that can change while a download is in progress.
    let asset_url = format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{asset_name}");

    let root = std::env::temp_dir().join(format!("TranslucentRust-update-{}", std::process::id()));
    let extract = root.join("package");
    std::fs::create_dir_all(&extract).map_err(|e| e.to_string())?;
    let archive = root.join(&asset_name);
    download(&asset_url, &archive)?;
    let archive_text = archive.to_string_lossy().replace('\'', "''");
    let extract_text = extract.to_string_lossy().replace('\'', "''");
    let powershell = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        archive_text, extract_text
    );
    let result = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &powershell,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("powershell.exe: {e}"))?;
    if !result.status.success() {
        return Err("Could not extract the update package".into());
    }
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let install = current.parent().ok_or("Application directory not found")?;
    let needs_admin = std::env::var_os("ProgramFiles")
        .map(|program_files| install.starts_with(std::path::PathBuf::from(program_files)))
        .unwrap_or(false);
    let new_exe = extract.join("Translucent TB Rust.exe");
    if !new_exe.is_file() || !extract.join("ExplorerTAP.Rust.dll").is_file() {
        return Err("Update package does not contain the application and Rust backend".into());
    }
    let script = root.join("install-update.cmd");
    let pid = std::process::id();
    let elevation = if needs_admin {
        "if /I not \"%~1\"==\"elevated\" (powershell.exe -NoProfile -Command \"Start-Process -FilePath '%ComSpec%' -ArgumentList '/d /c \"\"%~f0\"\" elevated' -Verb RunAs\" & exit /b)\r\n"
    } else {
        ""
    };
    let script_text = format!(
        "@echo off\r\n\
         {elevation}\
         timeout /t 2 /nobreak >nul\r\n\
         :wait\r\n\
           tasklist /FI \"PID eq {pid}\" | find \"{pid}\" >nul\r\n\
           if not errorlevel 1 (timeout /t 1 /nobreak >nul & goto wait)\r\n\
           powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"$install='{}'; $exe=Join-Path $install 'Translucent TB Rust.exe'; Get-CimInstance Win32_Process | Where-Object {{ $_.ExecutablePath -eq $exe }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}; Get-ChildItem -LiteralPath $install -Force -Recurse | ForEach-Object {{ $_.IsReadOnly=$false }}\"\r\n\
           robocopy \"{}\" \"{}\" /E /R:3 /W:1 /NFL /NDL /NJH /NJS /NP >nul\r\n\
          if errorlevel 8 (echo Update failed. Package preserved in \"{}\". & exit /b 1)\r\n\
           rem Ask the installed executable to relaunch itself with Explorer's user token.\r\n\
           start \"\" /wait \"{}\" --relaunch-unelevated\r\n\
         del \"%~f0\"\r\n",
         install.display(),
         extract.display(),
         install.display(),
         root.display(),
         current.display()
    );
    std::fs::write(&script, script_text).map_err(|e| e.to_string())?;
    Command::new("cmd.exe")
        .args(["/D", "/C", &script.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not start updater: {e}"))?;
    Ok(UpdateResult::Started(tag.to_string()))
}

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
            // Ignoring a failed task deletion would silently keep the app
            // starting with Windows while the menu reports it is disabled.
            if task_enabled() && !scheduler(&["/Delete", "/TN", TASK, "/F"]) {
                return Err("Could not remove the Windows startup task".into());
            }
            let mut key = ptr::null_mut();
            let result = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                crate::windows::wide(RUN).as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut key,
            );
            if registry_missing(result) {
                // No Run key: there is no legacy value left to remove.
                return Ok(());
            }
            if result != 0 {
                return Err(format!("Registry error {result}"));
            }
            let result = RegDeleteValueW(key, crate::windows::wide("TranslucentRust").as_ptr());
            RegCloseKey(key);
            // The value is normally absent when the ONLOGON task was used.
            if registry_missing(result) {
                0
            } else {
                result
            }
        };
        if result == 0 {
            Ok(())
        } else {
            Err(format!("Registry error {result}"))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_versions_are_compared_without_the_v_prefix() {
        assert_eq!(version("v0.2.10"), Some((0, 2, 10)));
        assert_eq!(version("0.2.10"), Some((0, 2, 10)));
        assert!(version("v0.3.0") > version("v0.2.10"));
        assert!(version(VERSION).is_some());
        assert!(version("release") < Some((1, 0, 0)));
    }
    #[test]
    fn rejects_non_release_versions() {
        for value in ["vv0.3.0", "0.3.0.1", "0.3.0-beta", "0..3", ""] {
            assert_eq!(version(value), None, "{value}");
        }
    }
    #[test]
    fn absent_registry_entries_are_not_failures() {
        assert!(registry_missing(ERROR_FILE_NOT_FOUND));
        assert!(registry_missing(ERROR_PATH_NOT_FOUND));
        assert!(!registry_missing(0));
        assert!(!registry_missing(5)); // ERROR_ACCESS_DENIED
    }
}
