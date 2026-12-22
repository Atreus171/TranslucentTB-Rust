use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Desktop,
    Visible,
    Maximized,
    Start,
    Search,
    TaskView,
    OnBattery,
    Battery,
}
pub const STATES: [State; 8] = [
    State::Desktop,
    State::Visible,
    State::Maximized,
    State::Start,
    State::Search,
    State::TaskView,
    State::OnBattery,
    State::Battery,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Normal,
    Opaque,
    Clear,
    Blur,
    Acrylic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub accent: Mode,
    /// #RRGGBBAA, matching upstream.
    pub color: String,
    pub show_line: bool,
    pub blur_radius: f32,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: Mode::Clear,
            color: "#00000000".into(),
            show_line: false,
            blur_radius: 30.0,
        }
    }
}
impl Appearance {
    pub fn select_mode(&mut self, mode: Mode) {
        self.accent = mode;
        match mode {
            Mode::Clear => self.set_abgr(0),
            Mode::Blur => {
                // A solid tint hides the backdrop completely. Keep the hue,
                // but don't carry opaque-mode alpha into a blur selection.
                let color = self.abgr().unwrap_or(0);
                self.set_abgr((color & 0xFFFFFF) | ((color >> 24).min(64) << 24));
                if self.blur_radius < 60.0 {
                    self.blur_radius = 60.0;
                }
            }
            Mode::Acrylic if self.abgr().unwrap_or(0) >> 24 == 0 => self.set_abgr(0x66000000),
            _ => {}
        }
    }
    pub fn abgr(&self) -> Result<u32, String> {
        let value = self
            .color
            .strip_prefix('#')
            .ok_or("Color must start with #")?;
        let rgba = match value.len() {
            3 | 4 => {
                let short = u32::from_str_radix(value, 16).map_err(|_| "Invalid hex color")?;
                let short = if value.len() == 3 {
                    (short << 4) | 15
                } else {
                    short
                };
                (((short >> 12 & 15) * 17) << 24)
                    | (((short >> 8 & 15) * 17) << 16)
                    | (((short >> 4 & 15) * 17) << 8)
                    | ((short & 15) * 17)
            }
            6 => (u32::from_str_radix(value, 16).map_err(|_| "Invalid hex color")? << 8) | 255,
            8 => u32::from_str_radix(value, 16).map_err(|_| "Invalid hex color")?,
            _ => return Err("Color must be #RGB, #RGBA, #RRGGBB or #RRGGBBAA".into()),
        };
        Ok(((rgba & 255) << 24)
            | ((rgba >> 8 & 255) << 16)
            | ((rgba >> 16 & 255) << 8)
            | (rgba >> 24))
    }
    pub fn set_abgr(&mut self, color: u32) {
        self.color = format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            color & 255,
            color >> 8 & 255,
            color >> 16 & 255,
            color >> 24
        );
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub process_name: String,
    pub window_class: Option<String>,
    /// Case-sensitive substring, not a regex.
    pub window_title: Option<String>,
    pub appearance: Appearance,
    pub inactive: Option<Appearance>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub language: Language,
    pub desktop: Appearance,
    pub visible_window: Option<Appearance>,
    pub maximized_window: Option<Appearance>,
    pub start_opened: Option<Appearance>,
    pub search_opened: Option<Appearance>,
    pub task_view_opened: Option<Appearance>,
    pub on_battery: Option<Appearance>,
    pub battery_saver: Option<Appearance>,
    /// Foreground process rules take priority over dynamic window states.
    pub process_rules: Vec<Rule>,
    pub ignored_windows: Vec<WindowFilter>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowFilter {
    pub process_name: String,
    pub window_class: Option<String>,
    pub window_title: Option<String>,
}
impl WindowFilter {
    pub fn matches(&self, process: &str, class: &str, title: &str) -> bool {
        matches_window(
            &self.process_name,
            self.window_class.as_deref(),
            self.window_title.as_deref(),
            process,
            class,
            title,
        )
    }
}
pub fn matches_window(
    process: &str,
    class: Option<&str>,
    title: Option<&str>,
    actual_process: &str,
    actual_class: &str,
    actual_title: &str,
) -> bool {
    (!process.is_empty() || class.is_some() || title.is_some())
        && (process.is_empty() || process.eq_ignore_ascii_case(actual_process))
        && class.is_none_or(|c| c == actual_class)
        && title.is_none_or(|t| actual_title.contains(t))
}
pub fn path(name: &str) -> PathBuf {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    root.join("TranslucentRust").join(name)
}
pub fn diagnostics_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("diagnostics.log")))
        .unwrap_or_else(|| path("diagnostics.log"))
}
pub fn stamp() -> Option<(std::time::SystemTime, u64)> {
    let metadata = std::fs::metadata(path("settings.json")).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}
impl Config {
    pub fn appearance(&self, state: State) -> Option<&Appearance> {
        match state {
            State::Desktop => Some(&self.desktop),
            State::Visible => self.visible_window.as_ref(),
            State::Maximized => self.maximized_window.as_ref(),
            State::Start => self.start_opened.as_ref(),
            State::Search => self.search_opened.as_ref(),
            State::TaskView => self.task_view_opened.as_ref(),
            State::OnBattery => self.on_battery.as_ref(),
            State::Battery => self.battery_saver.as_ref(),
        }
    }
    pub fn appearance_mut(&mut self, state: State) -> Option<&mut Appearance> {
        match state {
            State::Desktop => Some(&mut self.desktop),
            State::Visible => self.visible_window.as_mut(),
            State::Maximized => self.maximized_window.as_mut(),
            State::Start => self.start_opened.as_mut(),
            State::Search => self.search_opened.as_mut(),
            State::TaskView => self.task_view_opened.as_mut(),
            State::OnBattery => self.on_battery.as_mut(),
            State::Battery => self.battery_saver.as_mut(),
        }
    }
    pub fn set_enabled(&mut self, state: State, enabled: bool) {
        let appearance = enabled.then(|| self.desktop.clone());
        match state {
            State::Desktop => {}
            State::Visible => self.visible_window = appearance,
            State::Maximized => self.maximized_window = appearance,
            State::Start => self.start_opened = appearance,
            State::Search => self.search_opened = appearance,
            State::TaskView => self.task_view_opened = appearance,
            State::OnBattery => self.on_battery = appearance,
            State::Battery => self.battery_saver = appearance,
        }
    }
    pub fn needs_windows(&self) -> bool {
        self.visible_window.is_some()
            || self.maximized_window.is_some()
            || !self.process_rules.is_empty()
    }
    pub fn needs_process_names(&self) -> bool {
        self.process_rules
            .iter()
            .any(|r| !r.process_name.is_empty())
            || self
                .ignored_windows
                .iter()
                .any(|r| !r.process_name.is_empty())
    }
    pub fn load() -> Result<Self, String> {
        let filename = path("settings.json");
        if !filename.exists() {
            let config = Self::default();
            config.save()?;
            return Ok(config);
        }
        let config: Self =
            serde_json::from_slice(&std::fs::read(filename).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        for appearance in std::iter::once(&config.desktop)
            .chain(config.visible_window.iter())
            .chain(config.maximized_window.iter())
            .chain(config.start_opened.iter())
            .chain(config.search_opened.iter())
            .chain(config.task_view_opened.iter())
            .chain(config.on_battery.iter())
            .chain(config.battery_saver.iter())
            .chain(config.process_rules.iter().map(|r| &r.appearance))
            .chain(
                config
                    .process_rules
                    .iter()
                    .filter_map(|r| r.inactive.as_ref()),
            )
        {
            appearance.abgr()?;
            if !appearance.blur_radius.is_finite()
                || !(0.0..=750.0).contains(&appearance.blur_radius)
            {
                return Err("blur_radius must be between 0 and 750".into());
            }
        }
        Ok(config)
    }
    pub fn save(&self) -> Result<(), String> {
        let filename = path("settings.json");
        std::fs::create_dir_all(filename.parent().unwrap()).map_err(|e| e.to_string())?;
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let temporary = filename.with_extension("tmp");
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
            file.write_all(&data)
                .and_then(|_| file.sync_all())
                .map_err(|e| e.to_string())?;
        }
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let source: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = filename.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe {
            MoveFileExW(
                source.as_ptr(),
                target.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rgba_to_abgr() {
        let mut a = Appearance {
            color: "#12345678".into(),
            ..Appearance::default()
        };
        assert_eq!(a.abgr().unwrap(), 0x78563412);
        a.set_abgr(0x78563412);
        assert_eq!(a.color, "#12345678");
    }
    #[test]
    fn clear_is_transparent() {
        assert_eq!(Appearance::default().abgr().unwrap(), 0);
    }
    #[test]
    fn bad_color_rejected() {
        let a = Appearance {
            color: "#xyz".into(),
            ..Appearance::default()
        };
        assert!(a.abgr().is_err());
    }
    #[test]
    fn config_round_trip() {
        let config = Config::default();
        let loaded: Config =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(config.desktop, loaded.desktop);
    }
    #[test]
    fn blur_does_not_inherit_opaque_tint() {
        let mut a = Appearance {
            color: "#123456FF".into(),
            ..Appearance::default()
        };
        a.select_mode(Mode::Blur);
        assert_eq!(a.abgr().unwrap(), 0x40563412);
        assert_eq!(a.blur_radius, 60.0);
    }
    #[test]
    fn clear_resets_all_tint_alpha() {
        let mut a = Appearance {
            color: "#123456FF".into(),
            ..Appearance::default()
        };
        a.select_mode(Mode::Clear);
        assert_eq!(a.abgr().unwrap(), 0);
    }
    #[test]
    fn upstream_color_forms_are_supported() {
        for (text, expected) in [
            ("#123", 0xff332211),
            ("#1234", 0x44332211),
            ("#123456", 0xff563412),
            ("#12345678", 0x78563412),
        ] {
            let a = Appearance {
                color: text.into(),
                ..Appearance::default()
            };
            assert_eq!(a.abgr().unwrap(), expected);
        }
    }
    #[test]
    fn old_settings_remain_valid() {
        let config: Config = serde_json::from_str(
            r##"{
            "desktop":{"accent":"clear","color":"#00000000","show_line":false,"blur_radius":30.0},
            "visible_window":null,"maximized_window":null,"process_rules":[]
        }"##,
        )
        .unwrap();
        assert_eq!(config.language, Language::Auto);
        assert!(!config.needs_windows());
    }
    #[test]
    fn window_filters_are_explicit_and_composable() {
        assert!(!matches_window("", None, None, "a.exe", "Class", "Title"));
        assert!(matches_window(
            "NOTEPad.exe",
            Some("Notepad"),
            Some("notes"),
            "notepad.EXE",
            "Notepad",
            "my notes.txt"
        ));
        assert!(!matches_window(
            "notepad.exe",
            Some("Other"),
            None,
            "notepad.exe",
            "Notepad",
            "notes"
        ));
    }
    #[test]
    fn on_battery_is_listed_before_battery_saver() {
        assert!(
            STATES.iter().position(|s| *s == State::OnBattery).unwrap()
                < STATES.iter().position(|s| *s == State::Battery).unwrap()
        );
        let mut config = Config::default();
        config.set_enabled(State::OnBattery, true);
        assert!(config.on_battery.is_some());
        assert!(config.battery_saver.is_none());
    }
}
