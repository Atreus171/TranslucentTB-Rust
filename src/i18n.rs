use serde::{Deserialize, Serialize};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    Pt,
    En,
    Es,
}
impl Language {
    pub fn resolved(self) -> Self {
        if self != Self::Auto {
            return self;
        }
        Self::from_langid(unsafe { GetUserDefaultUILanguage() })
    }
    pub fn from_langid(id: u16) -> Self {
        match id & 0x3ff {
            0x16 => Self::Pt,
            0x0a => Self::Es,
            _ => Self::En,
        }
    }
    pub fn text(self, key: Text) -> &'static str {
        let values = match key {
            Text::Desktop => ["Área de trabalho", "Desktop", "Escritorio"],
            Text::Visible => ["Janela visível", "Visible window", "Ventana visible"],
            Text::Maximized => ["Janela maximizada", "Maximized window", "Ventana maximizada"],
            Text::Start => ["Menu Iniciar", "Start menu", "Menú Inicio"],
            Text::Search => ["Pesquisa (experimental)", "Search (experimental)", "Búsqueda (experimental)"],
            Text::TaskView => ["Visão de Tarefas (experimental)", "Task View (experimental)", "Vista de tareas (experimental)"],
            Text::OnBattery => ["Na bateria", "On battery", "En batería"],
            Text::Battery => ["Economia de bateria", "Battery saver", "Ahorro de batería"],
            Text::Enabled => ["Ativado", "Enabled", "Activado"],
            Text::Normal => ["Normal", "Normal", "Normal"],
            Text::Opaque => ["Opaca", "Opaque", "Opaca"],
            Text::Clear => ["Transparente", "Clear", "Transparente"],
            Text::Blur => ["Desfoque", "Blur", "Desenfoque"],
            Text::Acrylic => ["Acrílico", "Acrylic", "Acrílico"],
            Text::Color => ["Cor e opacidade…", "Color and opacity…", "Color y opacidad…"],
            Text::Alpha => ["Opacidade", "Opacity", "Opacidad"],
            Text::Radius => ["Intensidade do desfoque", "Blur strength", "Intensidad del desenfoque"],
            Text::Light => ["Suave", "Light", "Suave"],
            Text::Medium => ["Médio", "Medium", "Medio"],
            Text::Strong => ["Forte", "Strong", "Fuerte"],
            Text::Border => ["Mostrar linha da barra", "Show taskbar border", "Mostrar borde de la barra"],
            Text::Startup => ["Iniciar com o Windows", "Start with Windows", "Iniciar con Windows"],
            Text::Language => ["Idioma", "Language", "Idioma"],
            Text::Auto => ["Automático (Windows)", "Automatic (Windows)", "Automático (Windows)"],
            Text::Edit => ["Configuração e regras…", "Settings and rules…", "Configuración y reglas…"],
            Text::Reload => ["Recarregar configuração", "Reload settings", "Recargar configuración"],
            Text::Diagnostics => ["Abrir diagnóstico", "Open diagnostics", "Abrir diagnóstico"],
            Text::Updates => ["Verificar atualizações", "Check for updates", "Buscar actualizaciones"],
            Text::UpdateCurrent => ["Você já está usando a versão mais recente.", "You are already using the latest version.", "Ya está usando la versión más reciente."],
            Text::UpdateStarted => ["Atualização encontrada e instalada. O aplicativo será reiniciado automaticamente.", "Update found and installed. The app will restart automatically.", "Actualización encontrada e instalada. La aplicación se reiniciará automáticamente."],
            Text::UpdateFailed => ["Não foi possível atualizar.", "Could not update.", "No se pudo actualizar."],
            Text::About => ["Sobre e créditos", "About and credits", "Acerca de y créditos"],
            Text::Quit => ["Sair e restaurar barra", "Exit and restore taskbar", "Salir y restaurar la barra"],
            Text::Cancel => ["Cancelar", "Cancel", "Cancelar"],
            Text::Apply => ["OK", "OK", "Aceptar"],
            Text::Preview => ["Prévia ao vivo em todos os monitores", "Live preview on all monitors", "Vista previa en todos los monitores"],
            Text::Already => ["O aplicativo já está aberto na bandeja.", "The app is already running in the system tray.", "La aplicación ya está abierta en la bandeja."],
            Text::ConfigError => ["Configuração inválida; arquivo preservado.", "Invalid settings; the file was preserved.", "Configuración no válida; el archivo se ha conservado."],
            Text::NativeError => ["Não foi possível aplicar o efeito após várias tentativas. Consulte o diagnóstico.", "Could not apply the effect after several attempts. See diagnostics.", "No se pudo aplicar el efecto después de varios intentos. Consulte el diagnóstico."],
            Text::SaveError => ["Não foi possível salvar.", "Could not save settings.", "No se pudo guardar la configuración."],
            Text::Credits => [
                "Translucent Rust 0.2.9\nControlador Rust/Win32 nativo, sem WebView.\n\nProjeto, direção e identidade visual: Atreus171\nhttps://github.com/Atreus171\n\nCréditos à equipe TranslucentTB e colaboradores.\nProjeto original: https://github.com/TranslucentTB/TranslucentTB\nExplorerTAP.dll oficial 2026.4, sem alterações.\n\nGPLv3. Não afiliado ao projeto original.\nIntegrações de Shell dependem da versão do Windows.",
                "Translucent Rust 0.2.9\nNative Rust/Win32 controller, no WebView.\n\nProject, direction and visual identity: Atreus171\nhttps://github.com/Atreus171\n\nCredits to the TranslucentTB team and contributors.\nOriginal project: https://github.com/TranslucentTB/TranslucentTB\nUnmodified official ExplorerTAP.dll 2026.4.\n\nGPLv3. Not affiliated with the upstream project.\nShell integrations depend on the Windows version.",
                "Translucent Rust 0.2.9\nControlador nativo Rust/Win32, sin WebView.\n\nProyecto, dirección e identidad visual: Atreus171\nhttps://github.com/Atreus171\n\nCréditos al equipo TranslucentTB y sus colaboradores.\nProyecto original: https://github.com/TranslucentTB/TranslucentTB\nExplorerTAP.dll oficial 2026.4 sin modificaciones.\n\nGPLv3. Sin afiliación al proyecto original.\nLas integraciones de Shell dependen de la versión de Windows."
            ],
        };
        values[match self.resolved() {
            Self::Pt => 0,
            Self::Es => 2,
            _ => 1,
        }]
    }
}
#[derive(Clone, Copy)]
pub enum Text {
    Desktop,
    Visible,
    Maximized,
    Start,
    Search,
    TaskView,
    OnBattery,
    Battery,
    Enabled,
    Normal,
    Opaque,
    Clear,
    Blur,
    Acrylic,
    Color,
    Alpha,
    Radius,
    Light,
    Medium,
    Strong,
    Border,
    Startup,
    Language,
    Auto,
    Edit,
    Reload,
    Diagnostics,
    Updates,
    UpdateCurrent,
    UpdateStarted,
    UpdateFailed,
    About,
    Quit,
    Cancel,
    Apply,
    Preview,
    Already,
    ConfigError,
    NativeError,
    SaveError,
    Credits,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_language_mapping() {
        assert_eq!(Language::from_langid(0x416), Language::Pt);
        assert_eq!(Language::from_langid(0x816), Language::Pt);
        assert_eq!(Language::from_langid(0xc0a), Language::Es);
        assert_eq!(Language::from_langid(0x409), Language::En);
        assert_eq!(Language::from_langid(0x411), Language::En);
    }
    #[test]
    fn credits_include_user_and_original_project_in_every_language() {
        for language in [Language::Pt, Language::En, Language::Es] {
            let credits = language.text(Text::Credits);
            assert!(credits.contains("https://github.com/Atreus171"));
            assert!(credits.contains("https://github.com/TranslucentTB/TranslucentTB"));
        }
    }
}
