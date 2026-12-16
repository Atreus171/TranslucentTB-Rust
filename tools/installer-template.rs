use std::{
    env,
    ffi::c_void,
    fs,
    path::{Path, PathBuf},
    ptr,
    process::Command,
    os::windows::ffi::OsStrExt,
    thread,
    time::Duration,
};

const PACKAGE: &[u8] = include_bytes!("__PACKAGE_PATH__");
const VERSION: &str = "__APP_VERSION__";
const CREATE_NO_WINDOW: u32 = 0x08000000;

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
extern "system" {
    fn GetShellWindow() -> RawHwnd;
    fn GetWindowThreadProcessId(window: RawHwnd, process_id: *mut u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> RawHandle;
    fn CloseHandle(handle: RawHandle) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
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

/// Starts the installed app using the existing Explorer user's token.
/// This is reliable from an elevated installer and avoids inheriting UAC
/// elevation from the installer process.
fn launch_unelevated(exe: &Path, working_directory: &Path) -> bool {
    unsafe {
        let shell = GetShellWindow();
        if shell.is_null() {
            return false;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(shell, &mut pid) == 0 {
            return false;
        }
        let explorer = OpenProcess(0x1000, 0, pid);
        if explorer.is_null() {
            return false;
        }
        let mut source_token = ptr::null_mut();
        let opened = OpenProcessToken(explorer, 0x0002 | 0x0008 | 0x0001, &mut source_token) != 0;
        CloseHandle(explorer);
        if !opened {
            return false;
        }
        let mut token = ptr::null_mut();
        let duplicated = DuplicateTokenEx(
            source_token,
            0x02000000 | 0x0002 | 0x0001 | 0x0008,
            ptr::null_mut(),
            2,
            1,
            &mut token,
        ) != 0;
        CloseHandle(source_token);
        if !duplicated {
            return false;
        }
        let application = wide(exe);
        let directory = wide(working_directory);
        let mut startup: StartupInfo = std::mem::zeroed();
        startup.cb = std::mem::size_of::<StartupInfo>() as u32;
        let mut info: ProcessInfo = std::mem::zeroed();
        let mut created = CreateProcessAsUserW(
            token,
            application.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            0x00000400 | CREATE_NO_WINDOW,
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
                0x00000400 | CREATE_NO_WINDOW,
                ptr::null_mut(),
                directory.as_ptr(),
                &mut startup,
                &mut info,
            ) != 0;
        }
        if created {
            CloseHandle(info.thread);
            CloseHandle(info.process);
        }
        CloseHandle(token);
        created
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn quote(value: &Path) -> String {
    value.to_string_lossy().replace('\'', "''")
}
fn run_powershell(command: &str) -> Result<(), String> {
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", command])
        .status()
        .map_err(|e| e.to_string())?;
    if result.success() {
        Ok(())
    } else {
        Err(format!("PowerShell terminou com {result}"))
    }
}
fn relaunch_as_admin() -> Result<bool, String> {
    if env::args().any(|arg| arg == "--elevated") {
        return Ok(false);
    }
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let command = format!(
        "Start-Process -FilePath '{}' -ArgumentList '--elevated' -Verb RunAs",
        quote(&exe)
    );
    run_powershell(&command)?;
    Ok(true)
}
fn copy_tree(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = destination.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            let source = entry.path();
            let mut last_error = None;
            for _ in 0..12 {
                match fs::copy(&source, &target) {
                    Ok(_) => {
                        last_error = None;
                        break;
                    }
                    Err(error) => {
                        last_error = Some(error);
                        thread::sleep(Duration::from_millis(500));
                    }
                }
            }
            if let Some(error) = last_error {
                return Err(format!("{} -> {}: {error}", source.display(), target.display()));
            }
        }
    }
    Ok(())
}
fn main() -> Result<(), String> {
    if relaunch_as_admin()? {
        return Ok(());
    }
    let program_files = env::var_os("ProgramFiles").ok_or("Program Files não encontrado")?;
    let install = PathBuf::from(program_files).join("Translucent TB Rust");
    let temp = env::temp_dir().join(format!("TranslucentRust-setup-{}", std::process::id()));
    let archive = temp.join("payload.zip");
    let extracted = temp.join("payload");
    fs::create_dir_all(&extracted).map_err(|e| e.to_string())?;
    fs::write(&archive, PACKAGE).map_err(|e| e.to_string())?;
    let command = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        quote(&archive), quote(&extracted)
    );
    run_powershell(&command)?;
    // An upgrade must release the old executable and ExplorerTAP handles
    // before replacing files in Program Files. The process name is specific
    // to this application, so this also closes copies installed in an older
    // location.
    // Ask the old instance to exit, but never wait on a GUI process that may
    // be stuck in Explorer/XAML teardown.
    let _ = Command::new(extracted.join("Translucent TB Rust.exe"))
        .arg("--shutdown")
        .spawn();
    run_powershell(
        "$ErrorActionPreference='Stop'; $session=(Get-Process -Id $PID).SessionId; \
         Get-CimInstance Win32_Process | Where-Object { \
         $_.Name -in @('Translucent TB Rust.exe','Translucent TB Rust Experimental.exe') -and \
         (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue).SessionId -eq $session } | \
         ForEach-Object { Invoke-CimMethod -InputObject $_ -MethodName Terminate | Out-Null }; \
         Start-Sleep -Milliseconds 1000",
    )?;
    let install_text = quote(&install);
    run_powershell(&format!(
        "$ErrorActionPreference='Stop'; $install='{}'; $exe=Join-Path $install 'Translucent TB Rust.exe'; \
         Get-CimInstance Win32_Process | Where-Object {{ $_.ExecutablePath -eq $exe }} | \
         ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}; \
         Start-Sleep -Milliseconds 750; \
         if (Test-Path -LiteralPath $install) {{ Get-ChildItem -LiteralPath $install -Force -Recurse | \
         ForEach-Object {{ $_.IsReadOnly = $false }}}}",
        install_text
    ))?;
    copy_tree(&extracted, &install)?;
    let exe = install.join("Translucent TB Rust.exe");
    let shortcut = PathBuf::from(env::var_os("APPDATA").ok_or("APPDATA não encontrado")?)
        .join("Microsoft\\Windows\\Start Menu\\Programs\\Translucent TB Rust.lnk");
    let ps = format!(
        "$s=New-Object -ComObject WScript.Shell; \
         $p=$s.CreateShortcut('{}'); $p.TargetPath='{}'; \
         $p.WorkingDirectory='{}'; $p.Save()",
        quote(&shortcut), quote(&exe), quote(&install)
    );
    run_powershell(&ps)?;
    let uninstall = install.join("uninstall.ps1");
    let uninstall_text = r#"param([switch]$Elevated)
$ErrorActionPreference='Stop'
if (!$Elevated) {
    Start-Process powershell.exe -Verb RunAs -Wait -ArgumentList ('-NoProfile -ExecutionPolicy Bypass -File "'+$PSCommandPath+'" -Elevated')
    exit
}
$install='__INSTALL__'
$exe=Join-Path $install 'Translucent TB Rust.exe'
if (Test-Path -LiteralPath $exe) { & $exe --shutdown }
Get-Process -Name 'Translucent TB Rust' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    if (!$_.WaitForExit(5000)) { Stop-Process -Id $_.Id -Force; $_.WaitForExit(5000) | Out-Null }
}
$xml=(& schtasks.exe /Query /TN '\TranslucentRust' /XML 2>$null) -join "`n"
if ($xml -and $xml.IndexOf($install,[StringComparison]::OrdinalIgnoreCase) -ge 0) {
    & schtasks.exe /Delete /TN '\TranslucentRust' /F | Out-Null
}
$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$value=(Get-ItemProperty -LiteralPath $run -ErrorAction SilentlyContinue).TranslucentRust
if ($value -and $value.IndexOf($install,[StringComparison]::OrdinalIgnoreCase) -ge 0) {
    Remove-ItemProperty -LiteralPath $run -Name TranslucentRust -ErrorAction SilentlyContinue
}
Remove-Item -LiteralPath '__SHORTCUT__' -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TranslucentTBRust' -Recurse -Force -ErrorAction SilentlyContinue
Set-Location $env:TEMP
Remove-Item -LiteralPath $install -Recurse -Force
# User settings in LOCALAPPDATA are deliberately preserved.
"#;
    fs::write(&uninstall, uninstall_text.replace("__INSTALL__", &quote(&install)).replace("__SHORTCUT__", &quote(&shortcut)))
        .map_err(|e| e.to_string())?;
    fs::write(install.join("uninstall.cmd"),
        "@echo off\r\npowershell.exe -NoProfile -ExecutionPolicy Bypass -File \"%~dp0uninstall.ps1\"\r\n")
        .map_err(|e| e.to_string())?;
    run_powershell(&format!(
        "$ErrorActionPreference='Stop'; $key='HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\TranslucentTBRust'; \
         New-Item -Path $key -Force | Out-Null; \
         New-ItemProperty -Path $key -Name DisplayName -Value 'Translucent TB Rust' -Force | Out-Null; \
         New-ItemProperty -Path $key -Name DisplayVersion -Value '{VERSION}' -Force | Out-Null; \
         New-ItemProperty -Path $key -Name DisplayIcon -Value '{}' -Force | Out-Null; \
         New-ItemProperty -Path $key -Name UninstallString -Value ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File \"'+'{}'+'\"') -Force | Out-Null",
        quote(&exe), quote(&uninstall),
    ))?;
    // The installer is elevated for Program Files. Wait for Explorer to
    // release the old TAP DLL, then create the app directly with Explorer's
    // normal user token. This avoids every fragile cmd/PowerShell/task
    // scheduler quoting path and guarantees no elevation inheritance.
    thread::sleep(Duration::from_secs(2));
    if !launch_unelevated(&exe, &install) {
        return Err("Não foi possível iniciar o aplicativo instalado sem elevação.".into());
    }
    let _ = fs::remove_dir_all(temp);
    Ok(())
}
