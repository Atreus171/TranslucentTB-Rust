#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod about;
mod backend;
mod color_dialog;
mod config;
mod coordinator;
mod i18n;
mod menu;
mod runtime;
mod shell_state;
mod system;
mod theme;
mod windows;

use config::{Config, Mode};
use i18n::{Language, Text};
use menu::Action;
use std::{fs::OpenOptions, io::Write, ptr};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND},
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{CreateMutexW, OpenMutexW, WaitForSingleObject},
    },
    UI::WindowsAndMessaging::{
        FindWindowW, LoadImageW, MessageBoxW, PostMessageW, IMAGE_ICON, LR_SHARED, MB_ICONERROR,
        MB_ICONINFORMATION, MB_OK, WM_CLOSE,
    },
};
fn message(language: Language, text: &str, error: bool) {
    let _ = language;
    if error {
        if notify_error(text) {
            return;
        }
        let details = explain_error(text);
        unsafe {
            MessageBoxW(
                ptr::null_mut(),
                windows::wide(&details).as_ptr(),
                windows::wide("Translucent Rust").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
        return;
    }
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            windows::wide(text).as_ptr(),
            windows::wide("Translucent Rust").as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
fn notify_error(text: &str) -> bool {
    let details = explain_error(text);
    log(&details);
    runtime::Runtime::notify("Translucent Rust", &details, true)
}
fn explain_error(text: &str) -> String {
    let explanation = text
        .split("0x")
        .nth(1)
        .and_then(|value| u32::from_str_radix(&value[..value.len().min(8)], 16).ok())
        .map(|code| match code {
            0x8000000A => "E_PENDING — a operação ainda não está pronta",
            0x80070057 => "E_INVALIDARG — argumento inválido",
            0x800705B4 => "WAIT_TIMEOUT — tempo limite excedido",
            0x80004005 => "E_FAIL — falha não especificada",
            0x80004001 => "E_NOTIMPL — operação não implementada",
            0x80040111 => "CLASS_E_CLASSNOTAVAILABLE — classe TAP indisponível",
            0x800401E3 => "MK_E_NOOBJECT — objeto TAP não encontrado",
            0x80070005 => "E_ACCESSDENIED — acesso negado",
            0x8001010E => "RPC_E_WRONG_THREAD — chamada na thread errada",
            _ => "HRESULT não mapeado — consulte o código hexadecimal",
        });
    match explanation {
        Some(explanation) if !text.contains(explanation) => format!("{text}\n{explanation}"),
        _ => text.to_owned(),
    }
}
fn log(text: &str) {
    let path = config::diagnostics_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Bounded log; no per-frame or successful-preview logging.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("previous.log"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{:?}: {text}", std::time::SystemTime::now());
    }
}
struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct App {
    // Release shell COM interfaces before Backend balances CoInitializeEx.
    shell: shell_state::ShellState,
    backend: Option<backend::Backend>,
    native: runtime::Runtime,
    menu: menu::Menu,
    config: Config,
    bars: Vec<HWND>,
    surfaces: Vec<windows::Surface>,
    startup: bool,
    preview: bool,
    language: Language,
    last_error: String,
    connection_failures: u32,
    refreshes: u64,
    settings_stamp: Option<(std::time::SystemTime, u64)>,
    config_error: String,
}
impl App {
    fn rebuild_menu(&mut self) -> Result<(), String> {
        let menu = menu::Menu::new(&self.config, self.startup)?;
        self.native.menu(menu.handle);
        self.menu = menu;
        self.language = self.config.language.resolved();
        Ok(())
    }
    fn command(&mut self, action: Action) -> Result<bool, String> {
        if backend::experimental() && matches!(action, Action::Startup | Action::Updates) {
            return Err("Experimental Rust TAP: automatic updates and Windows startup are disabled in this test build.".into());
        }
        let mut changed = true;
        match action {
            Action::Quit => return Ok(false),
            Action::Enabled(state) => self
                .config
                .set_enabled(state, self.config.appearance(state).is_none()),
            Action::Mode(state, mode) => {
                if let Some(a) = self.config.appearance_mut(state) {
                    a.select_mode(mode);
                }
            }
            Action::Alpha(state, alpha) => {
                if let Some(a) = self.config.appearance_mut(state) {
                    a.set_abgr((a.abgr()? & 0xFFFFFF) | (alpha << 24));
                }
            }
            Action::Radius(state, radius) => {
                if let Some(a) = self.config.appearance_mut(state) {
                    a.select_mode(Mode::Blur);
                    a.blur_radius = radius;
                }
            }
            Action::Border(state) => {
                if let Some(a) = self.config.appearance_mut(state) {
                    a.show_line = !a.show_line;
                }
            }
            Action::Color(state) => {
                if let Some(a) = self.config.appearance(state).cloned() {
                    let result = color_dialog::choose(
                        self.native.hwnd,
                        self.backend
                            .as_mut()
                            .ok_or("XAML backend ainda está inicializando")?,
                        &a,
                        self.language,
                    );
                    // Always restore the effective state, even after Cancel.
                    if let Some(backend) = self.backend.as_mut() {
                        backend.invalidate();
                    }
                    runtime::request(runtime::STATE);
                    if let Some(color) = result? {
                        if let Some(a) = self.config.appearance_mut(state) {
                            a.set_abgr(color);
                        }
                    } else {
                        changed = false;
                    }
                }
            }
            Action::Language(language) => self.config.language = language,
            Action::Startup => {
                system::set_startup(!self.startup)?;
                self.startup = system::startup_enabled();
                changed = false;
                self.rebuild_menu()?;
            }
            Action::Edit => {
                open_file("settings.json")?;
                changed = false;
            }
            Action::Diagnostics => {
                open_diagnostics()?;
                changed = false;
            }
            Action::Updates => {
                match system::update() {
                    Ok(system::UpdateResult::UpToDate(version)) => {
                        message(
                            self.language,
                            &format!("{}\n{version}", self.language.text(Text::UpdateCurrent)),
                            false,
                        );
                    }
                    Ok(system::UpdateResult::Started(version)) => {
                        log(&format!(
                            "Update {version} downloaded; closing for automatic restart"
                        ));
                        return Ok(false);
                    }
                    Err(error) => {
                        message(
                            self.language,
                            &format!("{}\n\n{error}", self.language.text(Text::UpdateFailed)),
                            true,
                        );
                    }
                }
                changed = false;
            }
            Action::Reload => {
                self.config = Config::load()?;
                self.settings_stamp = config::stamp();
                self.rebuild_menu()?;
                changed = false;
                if let Some(backend) = self.backend.as_mut() {
                    backend.invalidate();
                }
                runtime::request(runtime::TOPOLOGY | runtime::STATE);
            }
            Action::Restart => {
                system::restart()?;
                return Ok(false);
            }
            Action::About => {
                about::show(self.native.hwnd, self.language)?;
                log(&format!("Controller refresh count: {}", self.refreshes));
                changed = false;
            }
        }
        if changed {
            if !self.preview {
                self.config
                    .save()
                    .map_err(|e| format!("{}\n{e}", self.language.text(Text::SaveError)))?;
                self.settings_stamp = config::stamp();
            }
            self.rebuild_menu()?;
            if let Some(backend) = self.backend.as_mut() {
                backend.invalidate();
            }
            runtime::request(runtime::TOPOLOGY | runtime::STATE);
        }
        Ok(true)
    }
    fn refresh(&mut self, mut flags: u32) {
        if flags & runtime::CONFIG != 0 {
            flags &= !runtime::CONFIG;
            let stamp = config::stamp();
            if !self.preview && stamp != self.settings_stamp {
                match Config::load() {
                    Ok(config) => {
                        self.config = config;
                        self.settings_stamp = stamp;
                        self.config_error.clear();
                        if let Err(e) = self.rebuild_menu() {
                            log(&e);
                        }
                        if let Some(backend) = self.backend.as_mut() {
                            backend.invalidate();
                        }
                        flags |= runtime::STATE | runtime::TOPOLOGY;
                    }
                    Err(e) => {
                        if self.config_error != e {
                            log(&format!(
                                "Settings reload rejected; keeping active settings: {e}"
                            ));
                            self.config_error = e;
                        }
                    }
                }
            }
        }
        if flags == 0 {
            return;
        }
        self.refreshes += 1;
        if flags & runtime::RESYNC != 0 {
            if let Some(backend) = self.backend.as_mut() {
                backend.resync();
            }
        }
        runtime::dynamic(
            self.config.needs_windows()
                || self.config.start_opened.is_some()
                || self.config.search_opened.is_some()
                || self.config.task_view_opened.is_some(),
        );
        if flags & runtime::TRAY != 0 {
            self.native.readd_tray();
        }
        if flags & runtime::TOPOLOGY != 0 {
            self.bars = windows::taskbars();
            runtime::set_bars(&self.bars);
            let surfaces = windows::surfaces(&self.bars);
            if surfaces != self.surfaces {
                if let Some(backend) = self.backend.as_mut() {
                    backend.invalidate();
                }
                self.shell = shell_state::ShellState::default();
                log(&format!("Taskbar topology: {surfaces:?}"));
                self.surfaces = surfaces;
                self.native.readd_tray();
            }
            if self.language != self.config.language.resolved() {
                if let Err(e) = self.rebuild_menu() {
                    log(&e);
                }
            }
        }
        if self.bars.is_empty() {
            // Explorer may start after the ONLOGON task. Retry quickly while
            // its taskbar does not exist yet; once it appears, WinEvent and
            // display notifications take over.
            self.native.retry_in(250);
            return;
        }
        let shell = self.shell.status(&self.config);
        let appearances = windows::appearances(&self.config, &self.bars, shell);
        if self.backend.is_none() {
            match backend::Backend::load() {
                Ok(backend) => {
                    self.backend = Some(backend);
                    log("XAML backend initialized");
                }
                Err(error) => {
                    if self.last_error != error {
                        log(&error);
                        self.last_error = error;
                    }
                    self.native.retry_in(1_000);
                    return;
                }
            }
        }
        let Some(backend) = self.backend.as_mut() else {
            self.native.retry_in(250);
            return;
        };
        match backend.apply(&self.bars, &appearances) {
            Ok(()) => {
                if !self.last_error.is_empty() {
                    log("XAML connection recovered");
                }
                self.last_error.clear();
                self.connection_failures = 0;
                if let Some(ms) = backend.next_retry_ms() {
                    self.native.retry_in(ms);
                }
            }
            Err(e) => {
                let new_error = self.last_error != e;
                if new_error {
                    self.last_error.clone_from(&e);
                }
                self.connection_failures = self.connection_failures.saturating_add(1);
                // Explorer can report an invalid argument while a taskbar
                // XAML tree is being replaced (monitor changes, Explorer
                // restart, or a newly-created secondary taskbar). Retry
                // instead of showing a fatal dialog for this transient state.
                let transient = is_transient_native_error(&e);
                if new_error && transient {
                    notify_error(&e);
                } else if new_error && !transient {
                    notify_error(&format!("{}\n\n{e}", self.language.text(Text::NativeError)));
                }
                if self.connection_failures >= 3 {
                    // A service can remain alive while its XAML tree has
                    // already been replaced. Recreate the TAP connection
                    // instead of retrying the stale proxy forever.
                    backend.resync();
                    self.connection_failures = 0;
                    self.native.retry_in(250);
                } else {
                    self.native.retry_in(if transient { 500 } else { 1_000 });
                }
            }
        }
    }
}

fn is_transient_native_error(error: &str) -> bool {
    [
        "0x800401E3", // MK_E_UNAVAILABLE
        "0x8000000A", // E_PENDING while the XAML tree is registering
        "0x8000000E", // E_ILLEGAL_METHOD_CALL during tree replacement
        "0x80070057", // E_INVALIDARG during a XAML tree transition
        "0x800705B4", // ERROR_TIMEOUT while XAML Diagnostics starts
    ]
    .iter()
    .any(|code| error.contains(code))
}
fn open_file(name: &str) -> Result<(), String> {
    std::process::Command::new("notepad.exe")
        .arg(config::path(name))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
fn open_diagnostics() -> Result<(), String> {
    std::process::Command::new("notepad.exe")
        .arg(config::diagnostics_path())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--restart") {
        let old = unsafe {
            OpenMutexW(
                0x0010_0000,
                0,
                windows::wide("Local\\TranslucentRust-XAML").as_ptr(),
            )
        };
        if !old.is_null() {
            let result = unsafe { WaitForSingleObject(old, 10_000) };
            unsafe {
                CloseHandle(old);
            }
            if result != 0 && result != 0x80 {
                return Err(format!(
                    "Não foi possível aguardar a instância anterior (código {result})"
                ));
            }
        }
    }
    if args.iter().any(|a| a == "--relaunch-unelevated") {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        return system::launch_unelevated(&exe);
    }
    if args.iter().any(|a| a == "--about") {
        return about::show(ptr::null_mut(), Language::Auto);
    }
    if args.iter().any(|a| a == "--shutdown") {
        unsafe {
            let hwnd = FindWindowW(
                windows::wide("TranslucentRust.Native.0.2").as_ptr(),
                ptr::null(),
            );
            if !hwnd.is_null() {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--self-check") {
        let _backend = backend::Backend::load()?;
        if args.iter().any(|a| a == "--check-shell") {
            for view in [1, 2, 3, 25] {
                match coordinator::Coordinator::new(view) {
                    Ok(coordinator) => log(&format!(
                        "Shell contract probe {view}: visibility={:?}",
                        coordinator.visible()
                    )),
                    Err(error) => log(&format!(
                        "Shell contract probe {view}: unavailable ({error})"
                    )),
                }
            }
        }
        let icon = unsafe {
            LoadImageW(
                GetModuleHandleW(ptr::null()),
                windows::resource(1),
                IMAGE_ICON,
                32,
                32,
                LR_SHARED,
            )
        };
        if icon.is_null() {
            return Err("Embedded icon missing".into());
        }
        log("Self-check OK: XAML backend, embedded icon and COM; no injection performed");
        return Ok(());
    }
    let handle = unsafe {
        CreateMutexW(
            ptr::null(),
            0,
            windows::wide("Local\\TranslucentRust-XAML").as_ptr(),
        )
    };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let _instance = Instance(handle);
    if exists {
        message(Language::Auto, Language::Auto.text(Text::Already), false);
        return Ok(());
    }
    let mut config =
        Config::load().map_err(|e| format!("{}\n{e}", Language::Auto.text(Text::ConfigError)))?;
    let preview = args.iter().position(|a| a == "--preview");
    let language_override = args.iter().position(|a| a == "--language");
    if let Some(index) = language_override {
        config.language = match args.get(index + 1).map(String::as_str) {
            Some("auto") => Language::Auto,
            Some("pt") => Language::Pt,
            Some("en") => Language::En,
            Some("es") => Language::Es,
            Some("it") => Language::It,
            Some("hi") => Language::Hi,
            Some("uk") => Language::Uk,
            _ => return Err("Use --language auto|pt|en|es|it|hi|uk".into()),
        };
    }
    if let Some(index) = preview {
        let mode = match args.get(index + 1).map(String::as_str) {
            Some("clear") => Mode::Clear,
            Some("blur") => Mode::Blur,
            Some("opaque") => Mode::Opaque,
            _ => return Err("Use --preview clear|blur|opaque".into()),
        };
        config.desktop.select_mode(mode);
        if mode == Mode::Opaque {
            config.desktop.color = "#FF00FFFF".into();
        }
        for state in config::STATES.into_iter().skip(1) {
            config.set_enabled(state, false);
        }
        config.process_rules.clear();
    }
    let native = runtime::Runtime::new()?;
    let startup = system::startup_enabled();
    // Upgrade existing HKCU\Run installations transparently to the earlier
    // ONLOGON task without changing the user's enabled/disabled preference.
    if !backend::experimental() {
        system::migrate_to_early_startup(startup);
    }
    let menu = menu::Menu::new(&config, startup)?;
    native.menu(menu.handle);
    if let Some(index) = args.iter().position(|a| a == "--exit-after-ms") {
        if let Some(ms) = args.get(index + 1).and_then(|s| s.parse::<u32>().ok()) {
            native.exit_in(ms);
        }
    }
    let language = config.language.resolved();
    let mut app = App {
        shell: shell_state::ShellState::default(),
        backend: None,
        native,
        menu,
        config,
        bars: vec![],
        surfaces: vec![],
        startup,
        preview: preview.is_some() || language_override.is_some() || backend::experimental(),
        language,
        last_error: String::new(),
        connection_failures: 0,
        refreshes: 0,
        settings_stamp: config::stamp(),
        config_error: String::new(),
    };
    log(concat!(
        "Starting Translucent Rust ",
        env!("CARGO_PKG_VERSION"),
        " — native Win32 / event-driven"
    ));
    let result = loop {
        let mut quit = false;
        while let Some(id) = runtime::take_command() {
            if let Some(action) = app.menu.action(id) {
                match app.command(action) {
                    Ok(false) => {
                        quit = true;
                        break;
                    }
                    Err(e) => {
                        log(&e);
                        message(app.language, &e, true);
                    }
                    _ => {}
                }
            }
        }
        if quit {
            break Ok(());
        }
        let dirty = runtime::take_dirty();
        if dirty != 0 {
            app.refresh(dirty);
            continue;
        }
        match app.native.pump() {
            Ok(true) => {}
            Ok(false) => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    if let Some(backend) = app.backend.as_mut() {
        backend.restore();
    }
    result
}
fn main() {
    if let Err(e) = run() {
        log(&e);
        if std::env::args().any(|a| a == "--self-check") {
            std::process::exit(1);
        }
        message(Language::Auto, &e, true);
    }
}

#[cfg(test)]
mod tests {
    use super::{explain_error, is_transient_native_error};

    #[test]
    fn xaml_startup_errors_are_retried_without_a_fatal_dialog() {
        for error in [
            "Set XAML brush: HRESULT 0x8000000A",
            "Initialize XAML Diagnostics: HRESULT 0x800705B4",
            "Set XAML brush: HRESULT 0x80070057",
        ] {
            assert!(is_transient_native_error(error), "{error}");
        }
        assert!(!is_transient_native_error(
            "Set XAML border: HRESULT 0x80004005"
        ));
    }
    #[test]
    fn error_details_include_hresult_meaning() {
        assert!(explain_error("Set XAML brush: HRESULT 0x8000000A").contains("E_PENDING"));
        assert!(explain_error("Set XAML brush: HRESULT 0x80070057").contains("E_INVALIDARG"));
    }
}
