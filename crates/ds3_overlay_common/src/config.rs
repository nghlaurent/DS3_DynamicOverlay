use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::challenge::ChallengeConfig;
use crate::panel_layout::parse_panel_layout;

/// Which bosses appear in the checklist panel. Region detection always follows the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BossPanelScope {
    /// Only bosses belonging to the player's current region.
    #[default]
    CurrentRegion,
    /// Every boss, grouped by region (scrollable).
    AllRegions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayConfig {
    #[serde(default)]
    pub show_debug: bool,
    #[serde(default)]
    pub anchor: Anchor,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default = "default_offset_y")]
    pub offset_y: f32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default = "default_text_size")]
    pub text_size: f32,
    #[serde(default = "default_icon_size")]
    pub icon_size: f32,
    #[serde(default = "default_gray_tint")]
    pub gray_tint: f32,
    #[serde(default = "default_true")]
    pub use_item_icons: bool,
    #[serde(default)]
    pub icons_dir: Option<String>,
    #[serde(default = "default_layout_file")]
    pub layout_file: Option<String>,
    /// Hotkey to cycle layout sections (e.g. `"F8"`, `"Ctrl+Shift+F1"`).
    #[serde(default = "default_layout_section_hotkey")]
    pub layout_section_hotkey: Option<String>,
    /// Hotkey to toggle the regional boss checklist panel (e.g. `"F7"`).
    #[serde(default = "default_boss_panel_hotkey")]
    pub boss_panel_hotkey: Option<String>,
    /// Hotkey to show/hide the entire overlay (HUD + boss panel).
    #[serde(default = "default_hide_all_hotkey")]
    pub hide_all_hotkey: Option<String>,
    /// Hotkey for the independent, location-free randomized boss list.
    #[serde(default = "default_real_bosses_panel_hotkey", alias = "real_boss_panel_hotkey")]
    pub real_bosses_panel_hotkey: Option<String>,
    /// Boss panel filter: `current-region` or `all-regions` (player location is always tracked).
    #[serde(default = "default_boss_panel_scope")]
    pub boss_panel_scope: BossPanelScope,
    /// In `all-regions` mode, keep every boss region expanded instead of only following current.
    #[serde(default)]
    pub boss_panel_expand_all_regions: bool,
    /// Show the boss panel when the overlay starts.
    #[serde(default)]
    pub boss_panel_visible: bool,
    /// Show the independent Real-bosses panel at injection.
    #[serde(default)]
    pub real_boss_panel_visible: bool,
    /// Boss panel placement: `x,y,width,height` (pixels or `%`). Use `auto` or omit to follow the HUD.
    #[serde(default)]
    pub boss_panel_layout: Option<String>,
    /// Independent F10 window placement: x,y,width,height (pixels or %).
    #[serde(default)]
    pub real_boss_panel_layout: Option<String>,
    /// Initial layout section name; overrides `default_section` in the layout file.
    #[serde(default)]
    pub default_layout_section: Option<String>,
    /// DS3 table language (`en`, `fr`). Auto/omitted use Steam game language, with English fallback.
    #[serde(default)]
    pub boss_locale: Option<String>,
    /// Optional DS3 Data0.bdt; omit for vanilla check flags.
    #[serde(default, alias = "regulation_path")]
    pub data0_path: Option<String>,
    /// Trusted DS3 extractor executable (auto: companion/ or next to DLL when Data0 is set).
    #[serde(default)]
    pub checks_extractor_path: Option<String>,
    /// Optional seed mapstudio directory override; otherwise auto-discover beside data0_path.
    #[serde(default)]
    pub mapstudio_path: Option<String>,
    /// Optional seed event directory override; otherwise infer from the mapstudio folder.
    #[serde(default)]
    pub event_path: Option<String>,
    /// Hotkey to toggle the checks (boss + loot) checklist panel (e.g. `"F6"`).
    #[serde(default = "default_checks_panel_hotkey")]
    pub checks_panel_hotkey: Option<String>,
    /// Checks panel filter: `current-region` or `all-regions` (player location is always tracked).
    #[serde(default = "default_boss_panel_scope")]
    pub checks_panel_scope: BossPanelScope,
    /// In `all-regions` mode, keep every checks region expanded instead of only following current.
    #[serde(default)]
    pub checks_panel_expand_all_regions: bool,
    /// Show the checks panel when the overlay starts.
    #[serde(default)]
    pub checks_panel_visible: bool,
    /// Checks panel placement: `x,y,width,height` (pixels or `%`). Use `auto` or omit for the
    /// default left-edge placement.
    #[serde(default)]
    pub checks_panel_layout: Option<String>,
    /// Show the overlay when the DLL starts (toggle at runtime with `hide_all_hotkey`).
    #[serde(default = "default_true")]
    pub overlay_visible: bool,
    /// Keep the focus on the overlay: capture mouse/keyboard input while the overlay is
    /// hovered/interactive via hudhook, plus an ImGui software cursor.
    /// No DS3 game cursor state is modified.
    /// Disable to pass input through to the game.
    #[serde(default)]
    pub keep_overlay_focus: bool,
    /// Challenge mode (PB / failed runs), aligned with EROverlay boss challenge.
    #[serde(default)]
    pub challenge: ChallengeConfig,
    /// Native metric plugins loaded from `dir` next to the DLL.
    #[serde(default)]
    pub plugins: PluginsConfig,
    /// Write a diagnostic log file to `logs/ds3_overlay.log` next to the DLL. Off by default;
    /// enable it to troubleshoot injection/startup issues (e.g. the overlay not showing up).
    #[serde(default)]
    pub log_enabled: bool,
    /// Log verbosity filter. A level (`error`, `warn`, `info`, `debug`, `trace`) or a full
    /// `tracing` filter (e.g. `"info,ds3_overlay=debug"`). Omit for the default filter.
    /// The `RUST_LOG` environment variable, when set, always takes precedence.
    #[serde(default)]
    pub log_level: Option<String>,
}

// Retain the validated DS3 V0.8.9 default for missing keys, without changing
// the independent, currently unused checks panel scope.
fn default_boss_panel_scope() -> BossPanelScope {
    BossPanelScope::AllRegions
}

fn default_true() -> bool {
    true
}

fn default_offset_y() -> f32 {
    16.0
}

fn default_scale() -> f32 {
    1.0
}

fn default_text_size() -> f32 {
    18.0
}

fn default_icon_size() -> f32 {
    24.0
}

fn default_gray_tint() -> f32 {
    0.40
}

fn default_layout_file() -> Option<String> {
    Some("layouts/dashboard.toml".into())
}

fn default_boss_panel_hotkey() -> Option<String> {
    Some("F7".into())
}

fn default_checks_panel_hotkey() -> Option<String> {
    Some("F6".into())
}

fn default_layout_section_hotkey() -> Option<String> {
    Some("F8".into())
}

fn default_hide_all_hotkey() -> Option<String> {
    Some("F9".into())
}

fn default_real_bosses_panel_hotkey() -> Option<String> {Some("F10".into())}

fn default_plugins_dir() -> String {
    "plugins".into()
}

/// Where native metric plugins are loaded from. A missing directory is not created.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginsConfig {
    /// `false` skips discovery entirely.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Directory of `*.dll` plugins, absolute or relative to the overlay DLL.
    #[serde(default = "default_plugins_dir")]
    pub dir: String,
    /// File names (or stems) to ignore, so a plugin can be turned off without deleting it.
    #[serde(default)]
    pub disabled: Vec<String>,
}

impl Default for PluginsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dir: default_plugins_dir(),
            disabled: Vec::new(),
        }
    }
}

impl PluginsConfig {
    pub fn directory(&self, base: &Path) -> PathBuf {
        let path = Path::new(&self.dir);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            base.join(path)
        }
    }
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            show_debug: false,
            anchor: Anchor::TopRight,
            offset_x: 16.0,
            offset_y: 16.0,
            scale: 1.0,
            text_size: 18.0,
            icon_size: 24.0,
            gray_tint: 0.40,
            use_item_icons: true,
            icons_dir: None,
            layout_file: default_layout_file(),
            layout_section_hotkey: default_layout_section_hotkey(),
            boss_panel_hotkey: default_boss_panel_hotkey(),
            hide_all_hotkey: default_hide_all_hotkey(),
            real_bosses_panel_hotkey: default_real_bosses_panel_hotkey(),
            boss_panel_scope: default_boss_panel_scope(),
            boss_panel_expand_all_regions: false,
            boss_panel_visible: false,
            real_boss_panel_visible: false,
            boss_panel_layout: None,
            real_boss_panel_layout: None,
            default_layout_section: None,
            boss_locale: None,
            data0_path: None,
            checks_extractor_path: None,
            mapstudio_path: None,
            event_path: None,
            checks_panel_hotkey: default_checks_panel_hotkey(),
            checks_panel_scope: default_boss_panel_scope(),
            checks_panel_expand_all_regions: false,
            checks_panel_visible: false,
            checks_panel_layout: None,
            overlay_visible: true,
            keep_overlay_focus: false,
            challenge: ChallengeConfig::default(),
            log_enabled: false,
            log_level: None,
            plugins: PluginsConfig::default(),
        }
    }
}

impl OverlayConfig {
    /// Startup panels are mutually exclusive. Real-bosses takes priority.
    pub fn startup_panels(&self) -> (bool, bool, bool) {
        let real = self.real_boss_panel_visible;
        let bosses = !real && self.boss_panel_visible;
        let checks = !real && !bosses && self.checks_panel_visible;
        (bosses, checks, real)
    }

    pub fn validate_and_clamp(&mut self) {
        if !self.scale.is_finite() || self.scale <= 0.0 || self.scale > 4.0 {
            warn!("Invalid scale {}, clamping to 1.0", self.scale);
            self.scale = 1.0;
        }
        if !self.text_size.is_finite() || self.text_size <= 0.0 || self.text_size > 72.0 {
            warn!("Invalid text_size {}, clamping to 18.0", self.text_size);
            self.text_size = 18.0;
        }
        if !(0.0..=1.0).contains(&self.gray_tint) {
            warn!("Invalid gray_tint {}, clamping to 0.40", self.gray_tint);
            self.gray_tint = 0.40;
        }
        if !self.icon_size.is_finite() || self.icon_size <= 0.0 || self.icon_size > 128.0 {
            warn!("Invalid icon_size {}, clamping to 24.0", self.icon_size);
            self.icon_size = 24.0;
        }
        for (key, value) in [
            ("boss_panel_layout", &mut self.boss_panel_layout),
            ("checks_panel_layout", &mut self.checks_panel_layout),
            ("real_boss_panel_layout", &mut self.real_boss_panel_layout),
        ] {
            if let Some(raw) = value.as_deref() {
                if parse_panel_layout(raw).is_none() && !raw.trim().is_empty() {
                    if !raw.trim().eq_ignore_ascii_case("auto") {
                        warn!("Invalid {} {:?}, falling back to auto placement", key, raw);
                    }
                    *value = None;
                }
            }
        }
    }
}

impl BossPanelScope {
    pub fn parse_loose(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "all" | "all-regions" | "all_regions" | "allregions" => Self::AllRegions,
            _ => Self::CurrentRegion,
        }
    }
}

static OVERLAY_BASE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Base directory for config, assets and logs when running inside an injected DLL.
/// Call once from DllMain before any other overlay init (falls back to `current_exe()`).
pub fn set_overlay_base_dir(dir: PathBuf) {
    let _ = OVERLAY_BASE_DIR.set(dir);
}

pub fn default_config_path() -> PathBuf {
    default_base_dir().join("ds3_overlay.toml")
}

pub fn default_base_dir() -> PathBuf {
    OVERLAY_BASE_DIR
        .get()
        .cloned()
        .unwrap_or_else(default_exe_dir)
}

pub fn default_exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn default_icons_dir() -> PathBuf {
    default_base_dir().join("assets/icons")
}

pub fn resolve_configured_path(configured: Option<&Path>, base: &Path) -> PathBuf {
    match configured {
        Some(path) if path.is_absolute() => path.to_path_buf(),
        Some(path) => base.join(path),
        None => default_icons_dir(),
    }
}

pub fn load_or_create_config(path: &Path) -> Result<OverlayConfig> {
    if path.exists() {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config at {}", path.display()))?;
        let mut config: OverlayConfig = toml::from_str(&raw)
            .with_context(|| format!("Failed to parse config at {}", path.display()))?;
        config.validate_and_clamp();
        info!("Loaded config from {}", path.display());
        Ok(config)
    } else {
        let config = OverlayConfig::default();
        write_config(path, &config)?;
        info!("Created default config at {}", path.display());
        Ok(config)
    }
}

// Keep optional root settings discoverable even when the DLL generates its
// own default config instead of receiving the supplied TOML.
fn serialize_config(config: &OverlayConfig) -> Result<String> {
    let mut comments = String::new();
    if config.icons_dir.is_none() {
        comments.push_str("# icons_dir = \"assets/icons\"\n");
    }
    if config.boss_panel_layout.is_none() {
        comments.push_str("# boss_panel_layout = \"-5, 10, 25%, 92%\"\n");
    }
    if config.checks_panel_layout.is_none() {
        comments.push_str("# checks_panel_layout = \"5, 10, 25%, 92%\"\n");
    }
    if config.real_boss_panel_layout.is_none() {
        comments.push_str("# real_boss_panel_layout = \"-5, 10, 25%, 92%\"\n");
    }
    if config.data0_path.is_none() || config.checks_extractor_path.is_none() {
        comments.push_str("# Optional DS3 randomizer checks; source changes hot-reload the overlay.\n");
    }
    if config.data0_path.is_none() {
        comments.push_str("# data0_path = \"C:/.../ModEngine2/mod/Data0.bdt\"\n");
    }
    if config.checks_extractor_path.is_none() {
        comments.push_str("# checks_extractor_path = \"companion/ds3_checks_extractor.exe\"\n");
    }
    if config.log_level.is_none() {
        comments.push_str("# log_level = \"debug\"\n");
    }
    comments.push_str(&toml::to_string_pretty(config).context("Failed to serialize config")?);
    Ok(comments)
}

pub fn write_config(path: &Path, config: &OverlayConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let raw = serialize_config(config)?;
    fs::write(path, raw)
        .with_context(|| format!("Failed to write config to {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_settings_are_commented_by_default_and_parse_when_enabled() {
        let raw = serialize_config(&OverlayConfig::default()).unwrap();
        for key in ["icons_dir", "boss_panel_layout", "checks_panel_layout", "real_boss_panel_layout", "data0_path", "checks_extractor_path", "log_level"] {
            assert!(raw.contains(&format!("# {key} = ")));
        }
        assert!(!raw.contains("# mapstudio_path = ") && !raw.contains("# event_path = "));
        let default: OverlayConfig = toml::from_str(&raw).unwrap();
        assert!(default.icons_dir.is_none() && default.boss_panel_layout.is_none()
            && default.data0_path.is_none() && default.checks_extractor_path.is_none()
            && default.log_level.is_none());
        let enabled: OverlayConfig = toml::from_str(r#"
icons_dir = "custom/icons"
boss_panel_layout = "-5, 10, 25%, 92%"
data0_path = "example/Data0.bdt"
checks_extractor_path = "example/extractor.exe"
log_level = "debug"
"#).unwrap();
        let raw = serialize_config(&enabled).unwrap();
        let mut roundtrip: OverlayConfig = toml::from_str(&raw).unwrap();
        roundtrip.validate_and_clamp();
        assert_eq!(roundtrip.icons_dir.as_deref(),Some("custom/icons"));
        assert_eq!(roundtrip.boss_panel_layout.as_deref(),Some("-5, 10, 25%, 92%"));
        assert_eq!(roundtrip.data0_path.as_deref(),Some("example/Data0.bdt"));
        assert_eq!(roundtrip.checks_extractor_path.as_deref(),Some("example/extractor.exe"));
        assert_eq!(roundtrip.log_level.as_deref(),Some("debug"));
    }

    #[test]
    fn legacy_regulation_path_alias(){
        let c:OverlayConfig=toml::from_str("regulation_path = 'old/Data0.bdt'").unwrap();
        assert_eq!(c.data0_path.as_deref(),Some("old/Data0.bdt"));
        let serialized=serialize_config(&c).unwrap();
        assert!(serialized.contains("data0_path = "));
        assert!(!serialized.contains("regulation_path"));
        assert!(toml::from_str::<OverlayConfig>("data0_path = 'new'\nregulation_path = 'old'").is_err());
    }

    #[test]
    fn default_config_roundtrip() {
        let raw = toml::to_string(&OverlayConfig::default()).unwrap();
        let parsed: OverlayConfig = toml::from_str(&raw).unwrap();
        assert_eq!(
            parsed.layout_file.as_deref(),
            Some("layouts/dashboard.toml")
        );
        assert_eq!(parsed.anchor, Anchor::TopRight);
    }

    /// A config predating a hotkey key (or pruned by hand) must still resolve every default.
    /// These used to fall back to `None`, which silently disabled the key with no warning.
    #[test]
    fn hotkeys_default_when_absent_from_config() {
        let cfg: OverlayConfig = toml::from_str("").unwrap();
        assert_eq!(cfg.layout_section_hotkey.as_deref(), Some("F8"));
        assert_eq!(cfg.hide_all_hotkey.as_deref(), Some("F9"));
        assert_eq!(cfg.real_bosses_panel_hotkey.as_deref(), Some("F10"));
        assert_eq!(cfg.boss_panel_hotkey.as_deref(), Some("F7"));
        assert_eq!(cfg.checks_panel_hotkey.as_deref(), Some("F6"));
    }

    #[test]
    fn checks_panel_scope_defaults_to_all_and_accepts_both_values() {
        let missing:OverlayConfig=toml::from_str("").unwrap();
        assert_eq!(missing.checks_panel_scope,BossPanelScope::AllRegions);
        let current:OverlayConfig=toml::from_str("checks_panel_scope = \"current-region\"").unwrap();
        assert_eq!(current.checks_panel_scope,BossPanelScope::CurrentRegion);
    }

    #[test]
    fn boss_panel_scope_defaults_to_all_and_accepts_both_values() {
        let missing: OverlayConfig = toml::from_str("").unwrap();
        assert_eq!(missing.boss_panel_scope, BossPanelScope::AllRegions);
        assert_eq!(OverlayConfig::default().boss_panel_scope, BossPanelScope::AllRegions);
        let all: OverlayConfig = toml::from_str("boss_panel_scope = \"all-regions\"").unwrap();
        assert_eq!(all.boss_panel_scope, BossPanelScope::AllRegions);
        let current: OverlayConfig = toml::from_str("boss_panel_scope = \"current-region\"").unwrap();
        assert_eq!(current.boss_panel_scope, BossPanelScope::CurrentRegion);
        assert!(toml::from_str::<OverlayConfig>("boss_panel_scope = \"invalid\"").is_err());
        let serialized = toml::to_string(&current).unwrap();
        let parsed: OverlayConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed.boss_panel_scope, BossPanelScope::CurrentRegion);
    }

    #[test]
    fn plugins_default_when_absent_from_config() {
        let cfg: OverlayConfig = toml::from_str("").unwrap();
        assert!(cfg.plugins.enabled);
        assert_eq!(cfg.plugins.dir, "plugins");
        assert!(cfg.plugins.disabled.is_empty());

        let partial: OverlayConfig =
            toml::from_str("[plugins]\ndisabled = [\"answer\"]\n").unwrap();
        assert!(partial.plugins.enabled);
        assert_eq!(partial.plugins.dir, "plugins");
        assert_eq!(partial.plugins.disabled, vec!["answer".to_string()]);
    }

    #[test]
    fn new_option_defaults_and_partial_config() {
        for cfg in [OverlayConfig::default(),toml::from_str("").unwrap()] {
            assert!(!cfg.show_debug && !cfg.keep_overlay_focus);
            assert!(!cfg.boss_panel_visible && !cfg.checks_panel_visible && !cfg.real_boss_panel_visible);
            assert!(!cfg.boss_panel_expand_all_regions && !cfg.checks_panel_expand_all_regions);
            assert_eq!((cfg.scale,cfg.text_size,cfg.icon_size,cfg.gray_tint),(1.0,18.0,24.0,0.40));
        }
        let mut cfg=OverlayConfig{scale:f32::NAN,text_size:f32::INFINITY,icon_size:f32::NAN,..Default::default()};
        cfg.validate_and_clamp();
        assert_eq!((cfg.scale,cfg.text_size,cfg.icon_size),(1.0,18.0,24.0));
    }

    #[test]
    fn real_bosses_startup_visibility() {
        let default = OverlayConfig::default();
        assert_eq!(default.startup_panels(), (false, false, false));
        let cfg: OverlayConfig = toml::from_str("real_boss_panel_visible = true\nreal_boss_panel_hotkey = \"F11\"").unwrap();
        assert_eq!(cfg.real_bosses_panel_hotkey.as_deref(), Some("F11"));
        assert_eq!(cfg.startup_panels(), (false, false, true));
        let cfg = OverlayConfig { boss_panel_visible: true, checks_panel_visible: true, ..cfg };
        assert_eq!(cfg.startup_panels(), (false, false, true));
        let cfg = OverlayConfig { real_boss_panel_visible: false, ..cfg };
        assert_eq!(cfg.startup_panels(), (true, false, false));
        let cfg = OverlayConfig { boss_panel_visible: false, ..cfg };
        assert_eq!(cfg.startup_panels(), (false, true, false));
    }

    #[test]
    fn independent_panel_layout_options() {
        let mut cfg: OverlayConfig = toml::from_str(r#"
boss_panel_layout = "32, 120, 480, 900"
checks_panel_layout = "5, 10, 25%, 92%"
real_boss_panel_layout = "75%, 8%, 22%, 45%"
"#).unwrap();
        cfg.validate_and_clamp();
        assert_eq!(cfg.boss_panel_layout.as_deref(), Some("32, 120, 480, 900"));
        assert_eq!(cfg.checks_panel_layout.as_deref(), Some("5, 10, 25%, 92%"));
        assert_eq!(cfg.real_boss_panel_layout.as_deref(), Some("75%, 8%, 22%, 45%"));
        cfg.real_boss_panel_layout = Some("invalid".into());
        cfg.validate_and_clamp();
        assert!(cfg.real_boss_panel_layout.is_none());
        assert!(cfg.boss_panel_layout.is_some() && cfg.checks_panel_layout.is_some());
    }

    #[test]
    fn clamp_invalid_values() {
        let mut cfg = OverlayConfig {
            scale: -1.0,
            text_size: 999.0,
            ..Default::default()
        };
        cfg.validate_and_clamp();
        assert_eq!(cfg.scale, 1.0);
        assert_eq!(cfg.text_size, 18.0);
    }
}
