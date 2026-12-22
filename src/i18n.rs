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
    Zh,
    Ja,
    It,
    Fr,
    Ru,
    De,
    Ko,
    Pl,
    Nl,
    Tr,
    Hi,
    Uk,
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
            0x04 => Self::Zh,
            0x11 => Self::Ja,
            0x10 => Self::It,
            0x0c => Self::Fr,
            0x19 => Self::Ru,
            0x07 => Self::De,
            0x12 => Self::Ko,
            0x15 => Self::Pl,
            0x13 => Self::Nl,
            0x1f => Self::Tr,
            0x39 => Self::Hi,
            0x22 => Self::Uk,
            _ => Self::En,
        }
    }
    pub fn text(self, key: Text) -> &'static str {
        if let Some(value) = extra_text(self.resolved(), key) {
            return value;
        }
        let values = match key {
            Text::Desktop => ["Área de trabalho", "Desktop", "Escritorio", "桌面", "デスクトップ", "Desktop", "Bureau", "Рабочий стол"],
            Text::Visible => ["Janela visível", "Visible window", "Ventana visible", "可见窗口", "表示中のウィンドウ", "Finestra visibile", "Fenêtre visible", "Видимое окно"],
            Text::Maximized => ["Janela maximizada", "Maximized window", "Ventana maximizada", "最大化窗口", "最大化ウィンドウ", "Finestra massimizzata", "Fenêtre maximisée", "Развернутое окно"],
            Text::Start => ["Menu Iniciar", "Start menu", "Menú Inicio", "开始菜单", "スタートメニュー", "Menu Start", "Menu Démarrer", "Меню «Пуск»"],
            Text::Search => ["Pesquisa (experimental)", "Search (experimental)", "Búsqueda (experimental)", "搜索（实验性）", "検索（試験的）", "Ricerca (sperimentale)", "Recherche (expérimental)", "Поиск (экспериментально)"],
            Text::TaskView => ["Visão de Tarefas (experimental)", "Task View (experimental)", "Vista de tareas (experimental)", "任务视图（实验性）", "タスク ビュー（試験的）", "Visualizzazione attività (sperimentale)", "Vue des tâches (expérimental)", "Представление задач (экспериментально)"],
            Text::OnBattery => ["Na bateria", "On battery", "En batería", "使用电池", "バッテリー駆動", "A batteria", "Sur batterie", "От батареи"],
            Text::Battery => ["Economia de bateria", "Battery saver", "Ahorro de batería", "节电模式", "バッテリー節約", "Risparmio batteria", "Économiseur de batterie", "Экономия заряда"],
            Text::Enabled => ["Ativado", "Enabled", "Activado", "已启用", "有効", "Abilitato", "Activé", "Включено"],
            Text::Normal => ["Normal", "Normal", "Normal", "普通", "標準", "Normale", "Normal", "Обычный"],
            Text::Opaque => ["Opaca", "Opaque", "Opaca", "不透明", "不透明", "Opaco", "Opaque", "Непрозрачный"],
            Text::Clear => ["Transparente", "Clear", "Transparente", "透明", "透明", "Trasparente", "Transparent", "Прозрачный"],
            Text::Blur => ["Desfoque", "Blur", "Desenfoque", "模糊", "ぼかし", "Sfocatura", "Flou", "Размытие"],
            Text::Acrylic => ["Acrílico", "Acrylic", "Acrílico", "亚克力", "アクリル", "Acrilico", "Acrylique", "Акрил"],
            Text::Color => ["Cor e opacidade…", "Color and opacity…", "Color y opacidad…", "颜色和不透明度…", "色と不透明度…", "Colore e opacità…", "Couleur et opacité…", "Цвет и непрозрачность…"],
            Text::Alpha => ["Opacidade", "Opacity", "Opacidad", "不透明度", "不透明度", "Opacità", "Opacité", "Непрозрачность"],
            Text::Radius => ["Intensidade do desfoque", "Blur strength", "Intensidad del desenfoque", "模糊强度", "ぼかしの強さ", "Intensità sfocatura", "Intensité du flou", "Сила размытия"],
            Text::Light => ["Suave", "Light", "Suave", "轻度", "弱い", "Leggero", "Léger", "Слабый"],
            Text::Medium => ["Médio", "Medium", "Medio", "中度", "中", "Medio", "Moyen", "Средний"],
            Text::Strong => ["Forte", "Strong", "Fuerte", "重度", "強い", "Forte", "Fort", "Сильный"],
            Text::Border => ["Mostrar linha da barra", "Show taskbar border", "Mostrar borde de la barra", "显示任务栏边框", "タスク バーの境界線を表示", "Mostra bordo della barra", "Afficher la bordure de la barre", "Показывать границу панели задач"],
            Text::Startup => ["Iniciar com o Windows", "Start with Windows", "Iniciar con Windows", "随 Windows 启动", "Windows と同時に起動", "Avvia con Windows", "Démarrer avec Windows", "Запускать вместе с Windows"],
            Text::Language => ["Idioma", "Language", "Idioma", "语言", "言語", "Lingua", "Langue", "Язык"],
            Text::Auto => ["Automático (Windows)", "Automatic (Windows)", "Automático (Windows)", "自动（Windows）", "自動（Windows）", "Automatico (Windows)", "Automatique (Windows)", "Автоматически (Windows)"],
            Text::Edit => ["Configuração e regras…", "Settings and rules…", "Configuración y reglas…", "设置和规则…", "設定とルール…", "Impostazioni e regole…", "Paramètres et règles…", "Параметры и правила…"],
            Text::Reload => ["Recarregar configuração", "Reload settings", "Recargar configuración", "重新加载设置", "設定を再読み込み", "Ricarica impostazioni", "Recharger les paramètres", "Перезагрузить настройки"],
            Text::Restart => ["Reiniciar aplicativo", "Restart application", "Reiniciar aplicación", "重启应用", "アプリを再起動", "Riavvia applicazione", "Redémarrer l’application", "Перезапустить приложение"],
            Text::Diagnostics => ["Abrir diagnóstico", "Open diagnostics", "Abrir diagnóstico", "打开诊断", "診断を開く", "Apri diagnostica", "Ouvrir les diagnostics", "Открыть диагностику"],
            Text::Updates => ["Verificar atualizações", "Check for updates", "Buscar actualizaciones", "检查更新", "更新を確認", "Verifica aggiornamenti", "Rechercher des mises à jour", "Проверить обновления"],
            Text::UpdateCurrent => ["Você já está usando a versão mais recente.", "You are already using the latest version.", "Ya está usando la versión más reciente.", "你已使用最新版本。", "最新バージョンを使用しています。", "Stai già usando la versione più recente.", "Vous utilisez déjà la dernière version.", "Установлена последняя версия."],
            Text::UpdateFailed => ["Não foi possível atualizar.", "Could not update.", "No se pudo actualizar.", "无法更新。", "更新できませんでした。", "Impossibile aggiornare.", "Impossible de mettre à jour.", "Не удалось обновить."],
            Text::About => ["Sobre e créditos", "About and credits", "Acerca de y créditos", "关于和致谢", "概要とクレジット", "Informazioni e crediti", "À propos et crédits", "О программе и благодарности"],
            Text::Quit => ["Sair e restaurar barra", "Exit and restore taskbar", "Salir y restaurar la barra", "退出并还原任务栏", "終了してタスク バーを復元", "Esci e ripristina la barra", "Quitter et restaurer la barre", "Выйти и восстановить панель задач"],
            Text::Cancel => ["Cancelar", "Cancel", "Cancelar", "取消", "キャンセル", "Annulla", "Annuler", "Отмена"],
            Text::Apply => ["OK", "OK", "Aceptar", "确定", "OK", "OK", "OK", "ОК"],
            Text::Preview => ["Prévia ao vivo em todos os monitores", "Live preview on all monitors", "Vista previa en todos los monitores", "所有显示器实时预览", "すべてのモニターでライブ プレビュー", "Anteprima live su tutti i monitor", "Aperçu en direct sur tous les écrans", "Предпросмотр на всех мониторах"],
            Text::Already => ["O aplicativo já está aberto na bandeja.", "The app is already running in the system tray.", "La aplicación ya está abierta en la bandeja.", "应用已在系统托盘中运行。", "アプリは既にシステム トレイで実行されています。", "L'app è già in esecuzione nell'area di notifica.", "L’application est déjà dans la zone de notification.", "Приложение уже запущено в системном трее."],
            Text::ConfigError => ["Configuração inválida; arquivo preservado.", "Invalid settings; the file was preserved.", "Configuración no válida; el archivo se ha conservado.", "设置无效；文件已保留。", "設定が無効です。ファイルは保持されました。", "Impostazioni non valide; il file è stato conservato.", "Paramètres invalides ; le fichier a été conservé.", "Недопустимые настройки; файл сохранен."],
            Text::NativeError => ["Não foi possível aplicar o efeito após várias tentativas. Consulte o diagnóstico.", "Could not apply the effect after several attempts. See diagnostics.", "No se pudo aplicar el efecto después de varios intentos. Consulte el diagnóstico.", "多次尝试后仍无法应用效果。请查看诊断信息。", "何度か試行しましたが効果を適用できませんでした。診断を確認してください。", "Impossibile applicare l'effetto dopo diversi tentativi. Consulta la diagnostica.", "Impossible d’appliquer l’effet après plusieurs tentatives. Consultez les diagnostics.", "Не удалось применить эффект после нескольких попыток. См. диагностику."],
            Text::SaveError => ["Não foi possível salvar.", "Could not save settings.", "No se pudo guardar la configuración.", "无法保存设置。", "設定を保存できませんでした。", "Impossibile salvare le impostazioni.", "Impossible d’enregistrer les paramètres.", "Не удалось сохранить настройки."],
            Text::Credits => [
                "Translucent Rust 0.3.5\nControlador e backend Rust/Win32 nativos, sem WebView.\n\nProjeto, direção e identidade visual: Atreus171\nhttps://github.com/Atreus171\n\nBackend Rust TAP, baseado no ExplorerTAP 2026.4.\nCréditos à equipe TranslucentTB e colaboradores.\nProjeto original: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Não afiliado ao projeto original.\nIntegrações de Shell dependem da versão do Windows.",
                "Translucent Rust 0.3.5\nNative Rust/Win32 controller and backend, no WebView.\n\nProject, direction and visual identity: Atreus171\nhttps://github.com/Atreus171\n\nRust TAP backend, based on ExplorerTAP 2026.4.\nCredits to the TranslucentTB team and contributors.\nOriginal project: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Not affiliated with the upstream project.\nShell integrations depend on the Windows version.",
                "Translucent Rust 0.3.5\nControlador y backend nativos Rust/Win32, sin WebView.\n\nProyecto, dirección e identidad visual: Atreus171\nhttps://github.com/Atreus171\n\nBackend Rust TAP, basado en ExplorerTAP 2026.4.\nCréditos al equipo TranslucentTB y sus colaboradores.\nProyecto original: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Sin afiliación al proyecto original.\nLas integraciones de Shell dependen de la versión de Windows.",
                "Translucent Rust 0.3.5\n原生 Rust/Win32 控制器和后端，无 WebView。\n\n项目、方向和视觉身份：Atreus171\nhttps://github.com/Atreus171\n\nRust TAP 后端基于 ExplorerTAP 2026.4。\n感谢 TranslucentTB 团队和贡献者。\n原始项目：https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3。不隶属于原项目。\nShell 集成取决于 Windows 版本。",
                "Translucent Rust 0.3.5\nネイティブ Rust/Win32 コントローラーとバックエンド（WebView なし）。\n\nプロジェクト、方向性、ビジュアル アイデンティティ：Atreus171\nhttps://github.com/Atreus171\n\nExplorerTAP 2026.4 に基づく Rust TAP バックエンド。\nTranslucentTB チームと貢献者に感謝します。\n原著プロジェクト：https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3。上流プロジェクトとは無関係です。\nShell 統合は Windows のバージョンに依存します。",
                "Translucent Rust 0.3.5\nController e backend Rust/Win32 nativi, senza WebView.\n\nProgetto, direzione e identità visiva: Atreus171\nhttps://github.com/Atreus171\n\nBackend Rust TAP basato su ExplorerTAP 2026.4.\nCrediti al team TranslucentTB e ai collaboratori.\nProgetto originale: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Non affiliato al progetto originale.\nLe integrazioni Shell dipendono dalla versione di Windows.",
                "Translucent Rust 0.3.5\nContrôleur et backend Rust/Win32 natifs, sans WebView.\n\nProjet, direction et identité visuelle : Atreus171\nhttps://github.com/Atreus171\n\nBackend Rust TAP basé sur ExplorerTAP 2026.4.\nCrédits à l’équipe TranslucentTB et aux contributeurs.\nProjet original : https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Non affilié au projet d’origine.\nLes intégrations Shell dépendent de la version de Windows.",
                "Translucent Rust 0.3.5\nНативные контроллер и бэкенд Rust/Win32 без WebView.\n\nПроект, направление и визуальный стиль: Atreus171\nhttps://github.com/Atreus171\n\nБэкенд Rust TAP на основе ExplorerTAP 2026.4.\nБлагодарность команде TranslucentTB и участникам.\nИсходный проект: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Не связан с исходным проектом.\nИнтеграция с Shell зависит от версии Windows."
            ],
        };
        values[match self.resolved() {
            Self::Pt => 0,
            Self::Es => 2,
            Self::Zh => 3,
            Self::Ja => 4,
            Self::It => 5,
            Self::Fr => 6,
            Self::Ru => 7,
            Self::En
            | Self::Auto
            | Self::De
            | Self::Ko
            | Self::Pl
            | Self::Nl
            | Self::Tr
            | Self::Hi
            | Self::Uk => 1,
        }]
    }
}
fn extra_text(language: Language, key: Text) -> Option<&'static str> {
    let value = match language {
        Language::De => match key {
            Text::Desktop => "Desktop",
            Text::Visible => "Sichtbares Fenster",
            Text::Maximized => "Maximiertes Fenster",
            Text::Start => "Startmenü",
            Text::Search => "Suche (experimentell)",
            Text::TaskView => "Taskansicht (experimentell)",
            Text::OnBattery => "Akkubetrieb",
            Text::Battery => "Energiesparmodus",
            Text::Enabled => "Aktiviert",
            Text::Opaque => "Deckend",
            Text::Clear => "Transparent",
            Text::Blur => "Unschärfe",
            Text::Acrylic => "Acryl",
            Text::Color => "Farbe und Deckkraft…",
            Text::Alpha => "Deckkraft",
            Text::Radius => "Unschärfestärke",
            Text::Light => "Leicht",
            Text::Medium => "Mittel",
            Text::Strong => "Stark",
            Text::Border => "Taskleistenrand anzeigen",
            Text::Startup => "Mit Windows starten",
            Text::Language => "Sprache",
            Text::Auto => "Automatisch (Windows)",
            Text::Edit => "Einstellungen und Regeln…",
            Text::Reload => "Einstellungen neu laden",
            Text::Restart => "Anwendung neu starten",
            Text::Diagnostics => "Diagnose öffnen",
            Text::Updates => "Nach Updates suchen",
            Text::UpdateCurrent => "Sie verwenden bereits die neueste Version.",
            Text::UpdateFailed => "Update konnte nicht durchgeführt werden.",
            Text::About => "Über und Danksagungen",
            Text::Quit => "Beenden und Taskleiste wiederherstellen",
            Text::Cancel => "Abbrechen",
            Text::Apply => "OK",
            Text::Preview => "Live-Vorschau auf allen Monitoren",
            Text::Already => "Die App läuft bereits im Infobereich.",
            Text::ConfigError => "Ungültige Einstellungen; Datei wurde erhalten.",
            Text::NativeError => {
                "Effekt konnte nach mehreren Versuchen nicht angewendet werden. Diagnose prüfen."
            }
            Text::SaveError => "Einstellungen konnten nicht gespeichert werden.",
            Text::Normal => "Normal",
            Text::Credits => return None,
        },
        Language::Ko => match key {
            Text::Desktop => "바탕 화면",
            Text::Visible => "표시되는 창",
            Text::Maximized => "최대화된 창",
            Text::Start => "시작 메뉴",
            Text::Search => "검색 (실험적)",
            Text::TaskView => "작업 보기 (실험적)",
            Text::OnBattery => "배터리 사용",
            Text::Battery => "배터리 절약",
            Text::Enabled => "사용",
            Text::Opaque => "불투명",
            Text::Clear => "투명",
            Text::Blur => "흐림",
            Text::Acrylic => "아크릴",
            Text::Color => "색 및 불투명도…",
            Text::Alpha => "불투명도",
            Text::Radius => "흐림 강도",
            Text::Light => "약하게",
            Text::Medium => "중간",
            Text::Strong => "강하게",
            Text::Border => "작업 표시줄 테두리 표시",
            Text::Startup => "Windows와 함께 시작",
            Text::Language => "언어",
            Text::Auto => "자동 (Windows)",
            Text::Edit => "설정 및 규칙…",
            Text::Reload => "설정 다시 로드",
            Text::Restart => "앱 다시 시작",
            Text::Diagnostics => "진단 열기",
            Text::Updates => "업데이트 확인",
            Text::UpdateCurrent => "최신 버전을 사용하고 있습니다.",
            Text::UpdateFailed => "업데이트할 수 없습니다.",
            Text::About => "정보 및 크레딧",
            Text::Quit => "종료하고 작업 표시줄 복원",
            Text::Cancel => "취소",
            Text::Apply => "확인",
            Text::Preview => "모든 모니터에서 실시간 미리 보기",
            Text::Already => "앱이 이미 시스템 트레이에서 실행 중입니다.",
            Text::ConfigError => "설정이 잘못되었습니다. 파일은 보존되었습니다.",
            Text::NativeError => "여러 번 시도했지만 효과를 적용할 수 없습니다. 진단을 확인하세요.",
            Text::SaveError => "설정을 저장할 수 없습니다.",
            Text::Normal => "보통",
            Text::Credits => return None,
        },
        Language::Pl => match key {
            Text::Desktop => "Pulpit",
            Text::Visible => "Widoczne okno",
            Text::Maximized => "Zmaksymalizowane okno",
            Text::Start => "Menu Start",
            Text::Search => "Wyszukiwanie (eksperymentalne)",
            Text::TaskView => "Widok zadań (eksperymentalny)",
            Text::OnBattery => "Na baterii",
            Text::Battery => "Oszczędzanie baterii",
            Text::Enabled => "Włączone",
            Text::Opaque => "Nieprzezroczysty",
            Text::Clear => "Przezroczysty",
            Text::Blur => "Rozmycie",
            Text::Acrylic => "Akryl",
            Text::Color => "Kolor i krycie…",
            Text::Alpha => "Krycie",
            Text::Radius => "Siła rozmycia",
            Text::Light => "Lekkie",
            Text::Medium => "Średnie",
            Text::Strong => "Silne",
            Text::Border => "Pokaż obramowanie paska zadań",
            Text::Startup => "Uruchamiaj z systemem Windows",
            Text::Language => "Język",
            Text::Auto => "Automatycznie (Windows)",
            Text::Edit => "Ustawienia i reguły…",
            Text::Reload => "Przeładuj ustawienia",
            Text::Restart => "Uruchom aplikację ponownie",
            Text::Diagnostics => "Otwórz diagnostykę",
            Text::Updates => "Sprawdź aktualizacje",
            Text::UpdateCurrent => "Używasz już najnowszej wersji.",
            Text::UpdateFailed => "Nie można zaktualizować.",
            Text::About => "Informacje i podziękowania",
            Text::Quit => "Zakończ i przywróć pasek zadań",
            Text::Cancel => "Anuluj",
            Text::Apply => "OK",
            Text::Preview => "Podgląd na żywo na wszystkich monitorach",
            Text::Already => "Aplikacja jest już uruchomiona w zasobniku systemowym.",
            Text::ConfigError => "Nieprawidłowe ustawienia; plik zachowano.",
            Text::NativeError => {
                "Nie można zastosować efektu po kilku próbach. Sprawdź diagnostykę."
            }
            Text::SaveError => "Nie można zapisać ustawień.",
            Text::Normal => "Normalny",
            Text::Credits => return None,
        },
        Language::Nl => match key {
            Text::Desktop => "Bureaublad",
            Text::Visible => "Zichtbaar venster",
            Text::Maximized => "Gemaximaliseerd venster",
            Text::Start => "Startmenu",
            Text::Search => "Zoeken (experimenteel)",
            Text::TaskView => "Taakweergave (experimenteel)",
            Text::OnBattery => "Op batterij",
            Text::Battery => "Batterijbesparing",
            Text::Enabled => "Ingeschakeld",
            Text::Opaque => "Ondoorzichtig",
            Text::Clear => "Transparant",
            Text::Blur => "Vervaging",
            Text::Acrylic => "Acryl",
            Text::Color => "Kleur en dekking…",
            Text::Alpha => "Dekking",
            Text::Radius => "Vervagingssterkte",
            Text::Light => "Licht",
            Text::Medium => "Gemiddeld",
            Text::Strong => "Sterk",
            Text::Border => "Taakbalkrand tonen",
            Text::Startup => "Starten met Windows",
            Text::Language => "Taal",
            Text::Auto => "Automatisch (Windows)",
            Text::Edit => "Instellingen en regels…",
            Text::Reload => "Instellingen opnieuw laden",
            Text::Restart => "Applicatie opnieuw starten",
            Text::Diagnostics => "Diagnose openen",
            Text::Updates => "Controleren op updates",
            Text::UpdateCurrent => "Je gebruikt al de nieuwste versie.",
            Text::UpdateFailed => "Bijwerken is niet gelukt.",
            Text::About => "Over en credits",
            Text::Quit => "Afsluiten en taakbalk herstellen",
            Text::Cancel => "Annuleren",
            Text::Apply => "OK",
            Text::Preview => "Live voorbeeld op alle monitoren",
            Text::Already => "De app wordt al uitgevoerd in het systeemvak.",
            Text::ConfigError => "Ongeldige instellingen; bestand is behouden.",
            Text::NativeError => {
                "Het effect kon na meerdere pogingen niet worden toegepast. Bekijk de diagnose."
            }
            Text::SaveError => "Instellingen konden niet worden opgeslagen.",
            Text::Normal => "Normaal",
            Text::Credits => return None,
        },
        Language::Tr => match key {
            Text::Desktop => "Masaüstü",
            Text::Visible => "Görünür pencere",
            Text::Maximized => "Büyütülmüş pencere",
            Text::Start => "Başlat menüsü",
            Text::Search => "Arama (deneysel)",
            Text::TaskView => "Görev Görünümü (deneysel)",
            Text::OnBattery => "Pil ile",
            Text::Battery => "Pil tasarrufu",
            Text::Enabled => "Etkin",
            Text::Opaque => "Opak",
            Text::Clear => "Saydam",
            Text::Blur => "Bulanıklık",
            Text::Acrylic => "Akrilik",
            Text::Color => "Renk ve opaklık…",
            Text::Alpha => "Opaklık",
            Text::Radius => "Bulanıklık gücü",
            Text::Light => "Hafif",
            Text::Medium => "Orta",
            Text::Strong => "Güçlü",
            Text::Border => "Görev çubuğu kenarlığını göster",
            Text::Startup => "Windows ile başlat",
            Text::Language => "Dil",
            Text::Auto => "Otomatik (Windows)",
            Text::Edit => "Ayarlar ve kurallar…",
            Text::Reload => "Ayarları yeniden yükle",
            Text::Restart => "Uygulamayı yeniden başlat",
            Text::Diagnostics => "Tanılamayı aç",
            Text::Updates => "Güncellemeleri denetle",
            Text::UpdateCurrent => "Zaten en son sürümü kullanıyorsunuz.",
            Text::UpdateFailed => "Güncelleme yapılamadı.",
            Text::About => "Hakkında ve katkıda bulunanlar",
            Text::Quit => "Çık ve görev çubuğunu geri yükle",
            Text::Cancel => "İptal",
            Text::Apply => "Tamam",
            Text::Preview => "Tüm monitörlerde canlı önizleme",
            Text::Already => "Uygulama sistem tepsisinde zaten çalışıyor.",
            Text::ConfigError => "Geçersiz ayarlar; dosya korundu.",
            Text::NativeError => {
                "Efekt birkaç denemeden sonra uygulanamadı. Tanılamayı kontrol edin."
            }
            Text::SaveError => "Ayarlar kaydedilemedi.",
            Text::Normal => "Normal",
            Text::Credits => return None,
        },
        Language::Hi => match key {
            Text::Desktop => "डेस्कटॉप",
            Text::Visible => "दृश्य विंडो",
            Text::Maximized => "अधिकतम की गई विंडो",
            Text::Start => "स्टार्ट मेनू",
            Text::Search => "खोज (प्रायोगिक)",
            Text::TaskView => "टास्क व्यू (प्रायोगिक)",
            Text::OnBattery => "बैटरी पर",
            Text::Battery => "बैटरी सेवर",
            Text::Enabled => "सक्षम",
            Text::Normal => "सामान्य",
            Text::Opaque => "अपारदर्शी",
            Text::Clear => "पारदर्शी",
            Text::Blur => "धुंधला",
            Text::Acrylic => "ऐक्रेलिक",
            Text::Color => "रंग और अपारदर्शिता…",
            Text::Alpha => "अपारदर्शिता",
            Text::Radius => "धुंधलेपन की तीव्रता",
            Text::Light => "हल्का",
            Text::Medium => "मध्यम",
            Text::Strong => "तेज़",
            Text::Border => "टास्कबार की सीमा दिखाएँ",
            Text::Startup => "Windows के साथ शुरू करें",
            Text::Language => "भाषा",
            Text::Auto => "स्वचालित (Windows)",
            Text::Edit => "सेटिंग और नियम…",
            Text::Reload => "सेटिंग फिर से लोड करें",
            Text::Restart => "ऐप फिर से शुरू करें",
            Text::Diagnostics => "निदान खोलें",
            Text::Updates => "अपडेट की जाँच करें",
            Text::UpdateCurrent => "आप पहले से नवीनतम संस्करण का उपयोग कर रहे हैं।",
            Text::UpdateFailed => "अपडेट नहीं किया जा सका।",
            Text::About => "परिचय और श्रेय",
            Text::Quit => "बाहर निकलें और टास्कबार पुनर्स्थापित करें",
            Text::Cancel => "रद्द करें",
            Text::Apply => "ठीक है",
            Text::Preview => "सभी मॉनिटर पर लाइव पूर्वावलोकन",
            Text::Already => "ऐप सिस्टम ट्रे में पहले से चल रहा है।",
            Text::ConfigError => "अमान्य सेटिंग; फ़ाइल सुरक्षित रखी गई है।",
            Text::NativeError => {
                "कई प्रयासों के बाद प्रभाव लागू नहीं किया जा सका। निदान देखें।"
            }
            Text::SaveError => "सेटिंग सहेजी नहीं जा सकी।",
            Text::Credits => {
                "Translucent Rust 0.3.5\nमूल Rust/Win32 नियंत्रक और बैकएंड, बिना WebView के।\n\nपरियोजना, दिशा और दृश्य पहचान: Atreus171\nhttps://github.com/Atreus171\n\nRust TAP बैकएंड, ExplorerTAP 2026.4 पर आधारित।\nTranslucentTB टीम और योगदानकर्ताओं को श्रेय।\nमूल परियोजना: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3। मूल परियोजना से संबद्ध नहीं।\nShell एकीकरण Windows संस्करण पर निर्भर करता है।"
            }
        },
        Language::Uk => match key {
            Text::Desktop => "Робочий стіл",
            Text::Visible => "Видиме вікно",
            Text::Maximized => "Розгорнуте вікно",
            Text::Start => "Меню «Пуск»",
            Text::Search => "Пошук (експериментально)",
            Text::TaskView => "Подання завдань (експериментально)",
            Text::OnBattery => "Від акумулятора",
            Text::Battery => "Заощадження заряду",
            Text::Enabled => "Увімкнено",
            Text::Normal => "Звичайний",
            Text::Opaque => "Непрозорий",
            Text::Clear => "Прозорий",
            Text::Blur => "Розмиття",
            Text::Acrylic => "Акрил",
            Text::Color => "Колір і прозорість…",
            Text::Alpha => "Прозорість",
            Text::Radius => "Інтенсивність розмиття",
            Text::Light => "Легкий",
            Text::Medium => "Середній",
            Text::Strong => "Сильний",
            Text::Border => "Показувати межу панелі завдань",
            Text::Startup => "Запускати разом із Windows",
            Text::Language => "Мова",
            Text::Auto => "Автоматично (Windows)",
            Text::Edit => "Параметри та правила…",
            Text::Reload => "Перезавантажити параметри",
            Text::Restart => "Перезапустити програму",
            Text::Diagnostics => "Відкрити діагностику",
            Text::Updates => "Перевірити оновлення",
            Text::UpdateCurrent => "Ви вже використовуєте найновішу версію.",
            Text::UpdateFailed => "Не вдалося оновити.",
            Text::About => "Про програму та подяки",
            Text::Quit => "Вийти й відновити панель завдань",
            Text::Cancel => "Скасувати",
            Text::Apply => "Гаразд",
            Text::Preview => "Попередній перегляд на всіх моніторах",
            Text::Already => "Програма вже працює в системному треї.",
            Text::ConfigError => "Недійсні параметри; файл збережено.",
            Text::NativeError => {
                "Не вдалося застосувати ефект після кількох спроб. Перегляньте діагностику."
            }
            Text::SaveError => "Не вдалося зберегти параметри.",
            Text::Credits => {
                "Translucent Rust 0.3.5\nНативні контролер і бекенд Rust/Win32 без WebView.\n\nПроєкт, напрямок і візуальна ідентичність: Atreus171\nhttps://github.com/Atreus171\n\nБекенд Rust TAP на основі ExplorerTAP 2026.4.\nПодяки команді TranslucentTB та учасникам.\nОригінальний проєкт: https://github.com/TranslucentTB/TranslucentTB\n\nGPLv3. Не пов’язано з оригінальним проєктом.\nІнтеграція із Shell залежить від версії Windows."
            }
        },
        _ => return None,
    };
    Some(value)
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
    Restart,
    Diagnostics,
    Updates,
    UpdateCurrent,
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
        assert_eq!(Language::from_langid(0x411), Language::Ja);
        assert_eq!(Language::from_langid(0x804), Language::Zh);
        assert_eq!(Language::from_langid(0x410), Language::It);
        assert_eq!(Language::from_langid(0x40c), Language::Fr);
        assert_eq!(Language::from_langid(0x419), Language::Ru);
        assert_eq!(Language::from_langid(0x407), Language::De);
        assert_eq!(Language::from_langid(0x412), Language::Ko);
        assert_eq!(Language::from_langid(0x415), Language::Pl);
        assert_eq!(Language::from_langid(0x413), Language::Nl);
        assert_eq!(Language::from_langid(0x41f), Language::Tr);
        assert_eq!(Language::from_langid(0x439), Language::Hi);
        assert_eq!(Language::from_langid(0x422), Language::Uk);
    }
    #[test]
    fn credits_include_user_and_original_project_in_every_language() {
        for language in [
            Language::Pt,
            Language::En,
            Language::Es,
            Language::Zh,
            Language::Ja,
            Language::It,
            Language::Fr,
            Language::Ru,
            Language::De,
            Language::Ko,
            Language::Pl,
            Language::Nl,
            Language::Tr,
            Language::Hi,
            Language::Uk,
        ] {
            let credits = language.text(Text::Credits);
            assert!(
                credits.contains(env!("CARGO_PKG_VERSION")),
                "{language:?} credits show a stale version"
            );
            assert!(credits.contains("https://github.com/Atreus171"));
            assert!(credits.contains("https://github.com/TranslucentTB/TranslucentTB"));
        }
    }
}
