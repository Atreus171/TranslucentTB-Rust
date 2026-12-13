use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr;
use windows_sys::Win32::System::Registry::*;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = "Atreus171/TranslucentTB-Rust";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TASK: &str = r"\TranslucentRust";
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub enum UpdateResult {
    UpToDate(String),
    Started(String),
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
            "2",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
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
        Err(format!("Download failed with status {}", output.status))
    }
}

pub fn update() -> Result<UpdateResult, String> {
    // Do not use api.github.com here: unauthenticated API requests are
    // rate-limited globally. The public releases/latest redirect is stable
    // and also works on Windows installations without credentials.
    let output = Command::new("curl.exe")
        .args([
            "-fLsS",
            "--connect-timeout",
            "10",
            "--max-time",
            "20",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            &format!("https://github.com/{REPOSITORY}/releases/latest"),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("curl.exe: {e}"))?;
    if !output.status.success() {
        return Err(format!("GitHub returned status {}", output.status));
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
          rem Start through Explorer so an elevated update does not elevate the app.\r\n\
          start \"\" explorer.exe \"{}\"\r\n\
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
}
