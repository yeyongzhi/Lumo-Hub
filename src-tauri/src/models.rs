use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct AppSettings { #[serde(default)] pub client:std::collections::HashMap<String,serde_json::Value>,
    #[serde(default)] pub product: ProductSettings,
    pub theme_mode: String,
    #[serde(default = "default_appearance_mode")]
    pub appearance_mode: String,
    pub accent: String,
    pub font_size: u8,
    #[serde(default = "default_border_radius")]
    pub border_radius: u8,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u16,
    #[serde(default = "default_common_launchers")]
    pub common_launchers: Vec<String>,
    pub welcome_completed: bool,
    #[serde(default = "default_home_layout")]
    pub home_layout: Vec<HomeWidget>,
    #[serde(default)] pub launcher: LauncherSettings,
    #[serde(default)] pub auto_backup: AutoBackupSettings,
    #[serde(default)] pub desktop_cards: DesktopCardsSettings,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProductSettings {
    pub close_to_tray: bool,
    pub autostart: bool,
    pub reminder_hour: u8,
    pub reminders: std::collections::HashMap<String, Vec<i64>>,
    pub pinned_stickies: Vec<String>,
    pub tag_catalog: Vec<String>,
    pub note_tags: std::collections::HashMap<String, Vec<String>>,
}
impl Default for ProductSettings {
    fn default()->Self { Self {close_to_tray:true,autostart:false,reminder_hour:9,reminders:Default::default(),pinned_stickies:vec![],note_tags:Default::default(),tag_catalog:vec![]} }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct HomeWidget { pub id: String, pub kind: String, pub size: String, #[serde(default)] pub selected_ids: Vec<String> }

pub const COMMON_LAUNCHER_IDS: &[&str] = &["computer", "recycle_bin", "explorer", "cmd", "powershell", "control_panel", "notepad", "calculator", "task_manager", "windows_settings"];
fn default_common_launchers() -> Vec<String> { COMMON_LAUNCHER_IDS.iter().map(|id| (*id).to_string()).collect() }

pub fn migrate_common_launchers(settings: &mut AppSettings) {
    const PREVIOUS_DEFAULTS: &[&str] = &["computer", "recycle_bin", "explorer", "cmd", "powershell", "control_panel", "notepad", "calculator"];
    if settings.common_launchers.iter().map(String::as_str).eq(PREVIOUS_DEFAULTS.iter().copied()) {
        settings.common_launchers = default_common_launchers();
    }
}

fn default_sidebar_width() -> u16 { 240 }

fn default_border_radius() -> u8 { 16 }
fn default_appearance_mode() -> String { "glass".into() }

fn default_home_layout() -> Vec<HomeWidget> {
    [("clock", "2x1"), ("countdowns", "2x1"), ("sticky", "1x1"), ("note", "1x1"), ("recent", "2x1")]
        .into_iter().map(|(kind, size)| HomeWidget { id: kind.into(), kind: kind.into(), size: size.into(), selected_ids: vec![] }).collect()
}

#[derive(Deserialize)]
struct DefaultAppearance {
    theme_mode: String,
    appearance_mode: String,
    accent: String,
    font_size: u8,
    border_radius: u8,
}

impl Default for AppSettings {
    fn default() -> Self {
        let appearance: DefaultAppearance = serde_json::from_str(include_str!("../../src/lib/default-appearance.json"))
            .expect("default appearance configuration must be valid");
        Self {
            client:Default::default(),product: ProductSettings::default(),
            theme_mode: appearance.theme_mode,
            appearance_mode: appearance.appearance_mode,
            accent: appearance.accent,
            font_size: appearance.font_size,
            border_radius: appearance.border_radius,
            sidebar_width: default_sidebar_width(),
            common_launchers: default_common_launchers(),
            welcome_completed: false,
            home_layout: default_home_layout(),
            launcher: LauncherSettings::default(), auto_backup: AutoBackupSettings::default(),
            desktop_cards: DesktopCardsSettings::default(),
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn launch_set_input_icon_is_three_state() {
        let keep: LaunchSetInput = serde_json::from_str(r#"{"name":"组"}"#).unwrap();
        assert_eq!(keep.icon_data, None);
        let clear: LaunchSetInput = serde_json::from_str(r#"{"name":"组","icon_data":null}"#).unwrap();
        assert_eq!(clear.icon_data, Some(None));
        let replace: LaunchSetInput = serde_json::from_str(r#"{"name":"组","icon_data":"data:image/png;base64,AAA"}"#).unwrap();
        assert!(replace.icon_data.is_some_and(|icon| icon.is_some()));
        let defaults: LaunchSetInput = serde_json::from_str(r#"{"name":"组"}"#).unwrap();
        assert!(defaults.items.is_empty());
        assert!(!defaults.autostart && !defaults.is_favorite);
        let items: LaunchSetInput = serde_json::from_str(
            r#"{"name":"组","items":[{"resource_id":"r1"},{"resource_id":null,"name_snapshot":"旧项","enabled":false}]}"#,
        )
        .unwrap();
        assert!(items.items[0].enabled);
        assert!(!items.items[1].enabled);
        assert_eq!(items.items[1].name_snapshot, "旧项");
    }

    #[test]
    fn previous_settings_receive_default_home_modules() {
        let settings: AppSettings = serde_json::from_str(r#"{"theme_mode":"dark","accent":"violet","font_size":14,"welcome_completed":true}"#).unwrap();
        assert_eq!(settings.home_layout.len(), 5);
        assert_eq!(settings.home_layout[0].kind, "clock");
        assert_eq!(settings.accent, "violet");
        assert_eq!(settings.border_radius, 16);
        assert_eq!(settings.sidebar_width, 240);
        assert_eq!(settings.common_launchers, default_common_launchers());
    }

    #[test]
    fn common_launchers_preserve_custom_and_empty_selection() {
        for ids in [vec!["computer".to_string(), "cmd".to_string()], vec![]] {
            let mut settings = AppSettings::default();
            settings.common_launchers = ids.clone();
            let restored: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(restored.common_launchers, ids);
        }
    }

    #[test]
    fn new_common_launchers_extend_previous_default_selection() {
        let mut settings: AppSettings = serde_json::from_str(r#"{"theme_mode":"dark","accent":"blue","font_size":14,"welcome_completed":true,"common_launchers":["computer","recycle_bin","explorer","cmd","powershell","control_panel","notepad","calculator"]}"#).unwrap();
        migrate_common_launchers(&mut settings);
        assert!(settings.common_launchers.contains(&"task_manager".to_string()));
        assert!(settings.common_launchers.contains(&"windows_settings".to_string()));
        let mut customized = AppSettings { common_launchers: vec!["cmd".into()], ..AppSettings::default() };
        migrate_common_launchers(&mut customized);
        assert_eq!(customized.common_launchers, vec!["cmd"]);
    }

    #[test]
    fn sidebar_width_survives_roundtrip() {
        for width in [100, 140, 180, 200, 220, 240, 260, 280] {
            let mut settings = AppSettings::default();
            settings.sidebar_width = width;
            let restored: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(restored.sidebar_width, width);
        }
    }

    #[test]
    fn desktop_cards_default_off_and_survive_roundtrip() {
        let legacy: AppSettings = serde_json::from_str(r#"{"theme_mode":"dark","accent":"blue","font_size":14,"welcome_completed":true}"#).unwrap();
        assert!(!legacy.desktop_cards.enabled);
        // 自动伸缩是后加开关，旧配置文件缺少字段时应保持开启。
        assert!(legacy.desktop_cards.auto_fit);
        assert_eq!(legacy.desktop_cards.item_view, "grid");
        assert_eq!(legacy.desktop_cards.item_icon_size, "medium");
        assert!(legacy.desktop_cards.show_item_names);
        let mut settings = AppSettings::default();
        assert!(!settings.desktop_cards.enabled);
        assert!(settings.desktop_cards.auto_fit);
        settings.desktop_cards.enabled = true;
        settings.desktop_cards.auto_fit = false;
        settings.desktop_cards.item_view = "list".into();
        settings.desktop_cards.item_icon_size = "large".into();
        settings.desktop_cards.show_item_names = false;
        let restored: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.desktop_cards.enabled);
        assert!(!restored.desktop_cards.auto_fit);
        assert_eq!(restored.desktop_cards.item_view, "list");
        assert_eq!(restored.desktop_cards.item_icon_size, "large");
        assert!(!restored.desktop_cards.show_item_names);
    }

    #[test]
    fn radius_settings_survive_roundtrip() {
        for radius in [0, 4, 8, 12, 16, 24] {
            let mut settings = AppSettings::default();
            settings.border_radius = radius;
            let restored: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(restored.border_radius, radius);
        }
    }

    #[test]
    fn custom_and_empty_layouts_survive_settings_roundtrip() {
        let mut settings = AppSettings::default();
        settings.home_layout = vec![HomeWidget { id: "custom-note".into(), kind: "note".into(), size: "2x2".into(), selected_ids: vec![] }];
        let restored: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.home_layout[0].id, "custom-note");
        assert_eq!(restored.home_layout[0].size, "2x2");
        settings.home_layout.clear();
        let restored: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.home_layout.is_empty());
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Sticky {
    pub id: String,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Countdown {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub target_date: String,
    pub repeat_type: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub target: String,
    pub group_id: Option<String>,
    pub is_favorite: bool,
    pub icon_path: Option<String>,
    #[serde(default)]
    pub icon_data: Option<String>,
    #[serde(default)]
    pub last_opened_at: Option<String>,
    #[serde(default)] pub aliases: String,
    #[serde(default)] pub usage_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ResourceGroup {
    pub id: String,
    pub name: String,
    pub sort_order: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LaunchSetItem {
    pub id: String,
    pub set_id: String,
    pub resource_id: Option<String>,
    pub name_snapshot: String,
    pub sort_order: i64,
    pub enabled: bool,
    /// 左连接资源得到的当前名称；为 None 表示成员已失效（资源被移除）。
    #[serde(default)]
    pub resource_name: Option<String>,
    #[serde(default)]
    pub resource_kind: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LaunchSet {
    pub id: String,
    pub name: String,
    pub icon_path: Option<String>,
    /// 读取时按 icon_path 装入的 data URL，便于前端直接展示。
    #[serde(default)]
    pub icon_data: Option<String>,
    pub description: String,
    pub is_favorite: bool,
    pub autostart: bool,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub items: Vec<LaunchSetItem>,
}

#[derive(Deserialize)]
pub struct LaunchSetItemInput {
    pub resource_id: Option<String>,
    #[serde(default)]
    pub name_snapshot: String,
    #[serde(default = "launch_set_item_enabled_default")]
    pub enabled: bool,
}
fn launch_set_item_enabled_default() -> bool { true }

#[derive(Deserialize)]
pub struct LaunchSetInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub items: Vec<LaunchSetItemInput>,
    /// 三态：缺省 = 保留现有图标，null = 清除，字符串 = 替换为该 PNG data URL。
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub icon_data: Option<Option<String>>,
}

fn deserialize_double_option<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Ok(Some(serde::Deserialize::deserialize(de)?))
}

#[derive(Clone, Serialize)]
pub struct LaunchSetFailure {
    pub name: String,
    pub error: String,
}

#[derive(Clone, Serialize)]
pub struct LaunchSetLaunchResult {
    pub total: usize,
    pub launched: Vec<String>,
    pub failed: Vec<LaunchSetFailure>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ScanCandidate {
    #[serde(default)] pub imported: bool,
    #[serde(default)]
    pub category: String,
    pub name: String,
    pub target: String,
    pub kind: String,
    pub source: String,
    #[serde(default)]
    pub icon_data: Option<String>,
    #[serde(default)]
    pub installation_path: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BootstrapInfo {
    pub data_follows_install: bool,
    pub data_dir: String,
    pub default_data_dir: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub kind: String,
    /// 匹配等级（0=名称完全匹配…5=路径命中），仅用于后端排序，不序列化到前端。
    #[serde(skip)]
    pub level: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LauncherSettings { #[serde(default = "launcher_enabled_default")] pub enabled: bool, #[serde(default = "launcher_shortcut_default")] pub shortcut: String, #[serde(default)] pub minimal_mode: bool, #[serde(default)] pub window_width: Option<u32>, #[serde(default)] pub window_height: Option<u32> }
fn launcher_enabled_default() -> bool { true }
fn launcher_shortcut_default() -> String { "Alt+Space".into() }
impl Default for LauncherSettings { fn default() -> Self { Self { enabled: true, shortcut: "Alt+Space".into(), minimal_mode: false, window_width: None, window_height: None } } }
#[derive(Clone, Serialize, Deserialize)]
pub struct AutoBackupSettings { pub enabled: bool, pub interval_hours: u32, pub retain: usize }
impl Default for AutoBackupSettings { fn default() -> Self { Self { enabled: true, interval_hours: 24, retain: 7 } } }
#[derive(Clone, Serialize, Deserialize)]
pub struct DesktopCardsSettings { #[serde(default)] pub enabled: bool, #[serde(default = "desktop_cards_auto_fit_default")] pub auto_fit: bool, #[serde(default = "desktop_cards_auto_fit_default")] pub adaptive_height: bool, #[serde(default = "desktop_cards_auto_fit_default")] pub allow_overlap: bool, #[serde(default = "desktop_cards_view_default")] pub item_view: String, #[serde(default = "desktop_cards_icon_size_default")] pub item_icon_size: String, #[serde(default = "desktop_cards_auto_fit_default")] pub show_item_names: bool }
fn desktop_cards_auto_fit_default() -> bool { true }
fn desktop_cards_view_default() -> String { "grid".into() }
fn desktop_cards_icon_size_default() -> String { "medium".into() }
impl Default for DesktopCardsSettings { fn default() -> Self { Self { enabled: false, auto_fit: true, adaptive_height: true, allow_overlap: true, item_view: desktop_cards_view_default(), item_icon_size: desktop_cards_icon_size_default(), show_item_names: true } } }
