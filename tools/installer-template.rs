use std::{
    env,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const PACKAGE: &[u8] = include_bytes!("__PACKAGE_PATH__");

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
            fs::copy(entry.path(), target).map_err(|e| e.to_string())?;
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
    run_powershell(
        "Get-Process -Name 'Translucent TB Rust' -ErrorAction SilentlyContinue | \
         Stop-Process -Force; Start-Sleep -Milliseconds 500",
    )?;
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
    let uninstall = install.join("uninstall.cmd");
    fs::write(
        &uninstall,
        format!(
            "@echo off\r\n\
             if /i not \"%~1\"==\"elevated\" (\r\n\
             powershell.exe -NoProfile -Command \"Start-Process cmd.exe -Verb RunAs -ArgumentList '/c \\\\\"%~f0\\\\\" elevated'\"\r\n\
             exit /b\r\n\
             )\r\n\
             reg delete \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\TranslucentTBRust\" /f >nul 2>nul\r\n\
             del \"{}\" >nul 2>nul\r\n\
             rmdir /s /q \"{}\"\r\n",
            shortcut.display(), install.display()
        ),
    )
    .map_err(|e| e.to_string())?;
    let _ = Command::new("reg.exe")
        .args([
            "ADD",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\TranslucentTBRust",
            "/v",
            "DisplayName",
            "/t",
            "REG_SZ",
            "/d",
            "Translucent TB Rust",
            "/f",
        ])
        .status();
    // The installer is elevated for Program Files. Launch the application
    // through the existing Explorer process so it keeps normal user
    // integrity; ExplorerTAP must match explorer.exe's integrity level.
    let _ = Command::new("explorer.exe").arg(&exe).spawn();
    let _ = fs::remove_dir_all(temp);
    Ok(())
}
