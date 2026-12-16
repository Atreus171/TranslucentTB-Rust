use std::{
    env,
    fs,
    path::{Path, PathBuf},
    process::Command,
    os::windows::process::CommandExt,
    thread,
    time::Duration,
};

const PACKAGE: &[u8] = include_bytes!("__PACKAGE_PATH__");
const VERSION: &str = "__APP_VERSION__";
const CREATE_NO_WINDOW: u32 = 0x08000000;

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
    // The installer is elevated for Program Files. Launch through Explorer
    // after a short delay so Explorer can finish unloading the old TAP DLL.
    // This also keeps the app at the user's integrity level.
    let launcher = env::temp_dir().join(format!(
        "TranslucentRust-launch-{}.cmd",
        std::process::id()
    ));
    fs::write(
        &launcher,
        format!(
            "@echo off\r\n\
             timeout /t 2 /nobreak >nul\r\n\
             powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command \
             \"$s=New-Object -ComObject Shell.Application; $s.ShellExecute('{}')\"\r\n\
             del \"%~f0\"\r\n",
            exe.display()
        ),
    )
    .map_err(|e| e.to_string())?;
    let _ = Command::new("cmd.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "/D",
            "/C",
            "call",
            &format!("\"{}\"", launcher.display()),
        ])
        .spawn();
    let _ = fs::remove_dir_all(temp);
    Ok(())
}
