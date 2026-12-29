//! Presentation-only settings. No game-reader or event-flag dependencies.
use serde::Deserialize;
use std::path::Path;

pub const FILE_NAME: &str = "ds3_layout.toml";

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    pub main: WindowLayout,
    pub items: WindowLayout,
    pub bosses: WindowLayout,
    pub plugins: WindowLayout,
    pub colors: Colors,
    pub metrics: Metrics,
    pub item_groups: ItemGroups,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            main: WindowLayout { position: Some([20.0, 20.0]), ..Default::default() },
            items: WindowLayout { size: Some([460.0, 550.0]), ..Default::default() },
            bosses: WindowLayout { size: Some([410.0, 550.0]), ..Default::default() },
            plugins: WindowLayout { size: Some([460.0, 550.0]), ..Default::default() },
            colors: Colors::default(),
            metrics: Metrics::default(),
            item_groups: ItemGroups::default(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowLayout {
    pub position: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
    pub font_scale: f32,
    pub locked: bool,
}
impl Default for WindowLayout {
    fn default() -> Self {
        Self { position: None, size: None, font_scale: 1.0, locked: false }
    }
}
impl WindowLayout {
    fn normalize(&mut self, fallback: &Self) {
        self.position = self.position.filter(|v| v.iter().all(|n| n.is_finite())).or(fallback.position);
        self.size = self.size.filter(|v| v.iter().all(|n| n.is_finite() && *n > 0.0))
            .map(|v| [v[0].clamp(120.0, 4096.0), v[1].clamp(80.0, 4096.0)])
            .or(fallback.size);
        self.font_scale = if self.font_scale.is_finite() { self.font_scale.clamp(0.5, 2.0) } else { 1.0 };
    }

    pub fn render(&self, ui: &imgui::Ui, name: &str, content: impl FnOnce()) {
        self.render_with_title(ui,name,true,content);
    }

    pub fn render_with_title(&self, ui: &imgui::Ui, name: &str, show_title: bool, content: impl FnOnce()) {
        let condition = if self.locked { imgui::Condition::Always } else { imgui::Condition::Once };
        let mut window = ui.window(name).title_bar(show_title).movable(!self.locked).resizable(!self.locked);
        let display = ui.io().display_size;
        if let Some([x, y]) = self.position {
            // Keep at least the title-bar area accessible after resolution changes.
            let bound = |v: f32, extent: f32| v.clamp(0.0, (extent - 40.0).max(0.0));
            window = window.position([bound(x, display[0]), bound(y, display[1])], condition);
        }
        if let Some([w, h]) = self.size {
            let bound = |v: f32, extent: f32| if extent.is_finite() && extent > 0.0 { v.min(extent) } else { v };
            window = window.size([bound(w, display[0]), bound(h, display[1])], condition);
        } else {
            window = window.always_auto_resize(true);
        }
        window.build(|| {
            ui.set_window_font_scale(self.font_scale);
            content();
        });
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    pub text: Option<[f32; 4]>,
    pub background: Option<[f32; 4]>,
    pub title: Option<[f32; 4]>,
    pub title_active: Option<[f32; 4]>,
    pub boss_region: Option<[f32; 4]>,
    pub boss_done: Option<[f32; 4]>,
    pub boss_pending: Option<[f32; 4]>,
    pub boss_unknown: Option<[f32; 4]>,
}
impl Colors {
    fn normalize(&mut self) {
        for color in [&mut self.text, &mut self.background, &mut self.title, &mut self.title_active,
            &mut self.boss_region, &mut self.boss_done, &mut self.boss_pending, &mut self.boss_unknown] {
            *color = (*color).filter(|v| v.iter().all(|n| n.is_finite()))
                .map(|v| v.map(|n| n.clamp(0.0, 1.0)));
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Metrics {
    pub status: bool,
    #[serde(rename = "character")]
    pub _character: bool, // retained only for old ds3_layout.toml files
    pub deaths: bool, pub ng_plus: bool,
    pub igt: bool, pub bosses: bool, pub boss_breakdown: bool, pub hotkeys: bool, pub plugins: bool,
}
impl Default for Metrics {
    fn default() -> Self {
        Self { status: true, _character: true, deaths: true, ng_plus: true,
            igt: true, bosses: true, boss_breakdown: true, hotkeys: true, plugins: true }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ItemGroups {
    pub upgrades: bool, pub cinders: bool, pub coals: bool, pub keys: bool, pub materials: bool, pub custom: bool, pub rings: bool,
}
impl Default for ItemGroups {
    fn default() -> Self {
        Self { upgrades: true, cinders: true, coals: true, keys: true, materials: true, custom: true, rings: true }
    }
}
impl ItemGroups {
    pub fn visible(&self, index: usize) -> bool {
        match index { 0 => self.upgrades, 1 => self.cinders, 2 => self.coals,
            3 => self.keys, 4 => self.materials, 5 => self.custom, 6 => self.rings, _ => true }
    }
}

impl Layout {
    fn parse(text: &str) -> Result<Self, toml::de::Error> {
        let mut layout: Self = toml::from_str(text)?;
        let defaults = Self::default();
        layout.main.normalize(&defaults.main);
        layout.items.normalize(&defaults.items);
        layout.bosses.normalize(&defaults.bosses);
        layout.plugins.normalize(&defaults.plugins);
        layout.colors.normalize();
        Ok(layout)
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => match Self::parse(&text) {
                Ok(layout) => { tracing::info!(?path, "Layout loaded"); layout }
                Err(e) => { tracing::warn!(?path, %e, "Invalid layout; using defaults"); Self::default() }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => { tracing::warn!(?path, %e, "Could not read layout; using defaults"); Self::default() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_layout_keeps_defaults() {
        let l = Layout::parse("[items]\nfont_scale=1.5\n[metrics]\ndeaths=false").unwrap();
        assert_eq!(l.main.position, Some([20.0, 20.0]));
        assert_eq!(l.items.size, Some([460.0, 550.0]));
        assert_eq!(l.items.font_scale, 1.5);
        assert!(!l.metrics.deaths && l.metrics.igt);
    }
    #[test]
    fn clamps_invalid_values_and_rejects_typos() {
        let l = Layout::parse("[main]\nfont_scale=99.0\nsize=[-1.0, 0.0]\n[colors]\ntext=[-1.0, 0.5, 2.0, 1.0]").unwrap();
        assert_eq!(l.main.font_scale, 2.0);
        assert_eq!(l.main.size, None);
        assert_eq!(l.colors.text, Some([0.0, 0.5, 1.0, 1.0]));
        assert!(Layout::parse("[metrics]\nigs=true").is_err());
    }
    #[test]
    fn hides_only_selected_group() {
        let l = Layout::parse("[item_groups]\ncoals=false").unwrap();
        assert_eq!((0..5).map(|i| l.item_groups.visible(i)).collect::<Vec<_>>(), vec![true,true,false,true,true]);
    }
}
