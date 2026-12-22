use crate::{
    config::{Config, Mode, State, STATES},
    i18n::{Language, Text},
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy)]
pub enum Action {
    Quit,
    Enabled(State),
    Mode(State, Mode),
    Color(State),
    Alpha(State, u32),
    Radius(State, f32),
    Border(State),
    Startup,
    Language(Language),
    Edit,
    Reload,
    Restart,
    Diagnostics,
    Updates,
    About,
}
pub struct Menu {
    pub handle: HMENU,
    commands: Vec<(u16, Action)>,
}
impl Menu {
    pub fn new(config: &Config, startup: bool) -> Result<Self, String> {
        let handle = unsafe { CreatePopupMenu() };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut menu = Self {
            handle,
            commands: vec![(1, Action::Quit)],
        };
        let language = config.language.resolved();
        for state in STATES {
            let text = match state {
                State::Desktop => Text::Desktop,
                State::Visible => Text::Visible,
                State::Maximized => Text::Maximized,
                State::Start => Text::Start,
                State::Search => Text::Search,
                State::TaskView => Text::TaskView,
                State::OnBattery => Text::OnBattery,
                State::Battery => Text::Battery,
            };
            let sub = menu.submenu(handle, language.text(text))?;
            let enabled = config.appearance(state).is_some();
            if state != State::Desktop {
                menu.item(
                    sub,
                    language.text(Text::Enabled),
                    Action::Enabled(state),
                    true,
                    enabled,
                )?;
                menu.separator(sub)?;
            }
            for (text, mode) in [
                (Text::Normal, Mode::Normal),
                (Text::Opaque, Mode::Opaque),
                (Text::Clear, Mode::Clear),
                (Text::Blur, Mode::Blur),
                (Text::Acrylic, Mode::Acrylic),
            ] {
                menu.item(
                    sub,
                    language.text(text),
                    Action::Mode(state, mode),
                    enabled,
                    config.appearance(state).is_some_and(|a| a.accent == mode),
                )?;
            }
            menu.separator(sub)?;
            menu.item(
                sub,
                language.text(Text::Color),
                Action::Color(state),
                enabled,
                false,
            )?;
            let alpha = menu.submenu(sub, language.text(Text::Alpha))?;
            for value in [0u32, 64, 128, 191, 255] {
                let checked = config
                    .appearance(state)
                    .is_some_and(|a| a.abgr().unwrap_or(0) >> 24 == value);
                menu.item(
                    alpha,
                    &format!("{}%", (value * 100 + 127) / 255),
                    Action::Alpha(state, value),
                    enabled,
                    checked,
                )?;
            }
            let radius = menu.submenu(sub, language.text(Text::Radius))?;
            for (text, value) in [
                (Text::Light, 30.0f32),
                (Text::Medium, 60.0),
                (Text::Strong, 120.0),
            ] {
                menu.item(
                    radius,
                    language.text(text),
                    Action::Radius(state, value),
                    enabled,
                    config
                        .appearance(state)
                        .is_some_and(|a| a.blur_radius == value),
                )?;
            }
            menu.item(
                sub,
                language.text(Text::Border),
                Action::Border(state),
                enabled,
                config.appearance(state).is_some_and(|a| a.show_line),
            )?;
        }
        menu.separator(handle)?;
        menu.item(
            handle,
            language.text(Text::Startup),
            Action::Startup,
            true,
            startup,
        )?;
        let languages = menu.submenu(handle, language.text(Text::Language))?;
        for (label, value) in [
            (language.text(Text::Auto), Language::Auto),
            ("Português", Language::Pt),
            ("English", Language::En),
            ("Español", Language::Es),
            ("中文", Language::Zh),
            ("日本語", Language::Ja),
            ("Italiano", Language::It),
            ("Français", Language::Fr),
            ("Русский", Language::Ru),
            ("Deutsch", Language::De),
            ("한국어", Language::Ko),
            ("Polski", Language::Pl),
            ("Nederlands", Language::Nl),
            ("Türkçe", Language::Tr),
            ("हिन्दी", Language::Hi),
            ("Українська", Language::Uk),
        ] {
            menu.item(
                languages,
                label,
                Action::Language(value),
                true,
                config.language == value,
            )?;
        }
        for (text, action) in [
            (Text::Edit, Action::Edit),
            (Text::Reload, Action::Reload),
            (Text::Restart, Action::Restart),
            (Text::Diagnostics, Action::Diagnostics),
            (Text::Updates, Action::Updates),
            (Text::About, Action::About),
        ] {
            menu.item(handle, language.text(text), action, true, false)?;
        }
        menu.separator(handle)?;
        unsafe {
            AppendMenuW(
                handle,
                MF_STRING,
                1,
                crate::windows::wide(language.text(Text::Quit)).as_ptr(),
            );
        }
        Ok(menu)
    }
    pub fn action(&self, id: u16) -> Option<Action> {
        self.commands
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, a)| *a)
    }
    fn item(
        &mut self,
        parent: HMENU,
        text: &str,
        action: Action,
        enabled: bool,
        checked: bool,
    ) -> Result<(), String> {
        let id = self.commands.len() as u16 + 1;
        let flags = MF_STRING
            | if checked { MF_CHECKED } else { MF_UNCHECKED }
            | if enabled { 0 } else { MF_GRAYED };
        if unsafe {
            AppendMenuW(
                parent,
                flags,
                id as usize,
                crate::windows::wide(text).as_ptr(),
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        self.commands.push((id, action));
        Ok(())
    }
    fn separator(&self, parent: HMENU) -> Result<(), String> {
        if unsafe { AppendMenuW(parent, MF_SEPARATOR, 0, std::ptr::null()) } == 0 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }
    fn submenu(&self, parent: HMENU, text: &str) -> Result<HMENU, String> {
        unsafe {
            let sub = CreatePopupMenu();
            if sub.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            if AppendMenuW(
                parent,
                MF_POPUP,
                sub as usize,
                crate::windows::wide(text).as_ptr(),
            ) == 0
            {
                DestroyMenu(sub);
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(sub)
        }
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.handle);
        }
    }
}
