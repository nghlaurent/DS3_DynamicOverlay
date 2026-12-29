// Ported from Sully / ER_DynamicOverlay (AGPL-3.0); adapted for DS3.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use hudhook::RenderContext;
use imgui::{ImColor32, TextureId, Ui};
use tracing::warn;

pub struct IconAtlas {
    textures: HashMap<String, TextureId>,
}

impl IconAtlas {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
        }
    }

    pub fn has(&self,key:&str)->bool { self.textures.contains_key(key) }

    pub fn load_keys(
        &mut self,
        render_ctx: &mut dyn RenderContext,
        icon_dirs: &[PathBuf],
        keys: &[String],
        enabled: bool,
    ) {
        self.textures.clear();

        if !enabled {
            return;
        }

        if !icon_dirs.iter().any(|dir| dir.is_dir()) {
            warn!(
                "Icons directories not found: {}",
                icon_dirs
                    .iter()
                    .map(|dir| dir.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return;
        }

        for key in keys {
            // DS3 uses configured raw IDs or user-defined icon keys, not ER goods.
            if key.is_empty() || key.len()>120 || !key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c,'_'|'-'|'.')) || key == "." || key == ".." { continue; }
            let file = format!("{}.png", key);
            let Some(path) = icon_dirs
                .iter()
                .map(|dir| dir.join(&file))
                .find(|path| path.is_file())
            else {
                continue;
            };
            match load_png_texture(render_ctx, &path) {
                Ok(tex_id) => {
                    self.textures.insert(key.clone(), tex_id);
                }
                Err(err) => {
                    warn!(key = %key, ?err, "Failed to load icon PNG");
                }
            }
        }

        if self.textures.is_empty() {
            warn!(
                "No DS3 PNG icons loaded from {} (text fallback enabled)",
                icon_dirs
                    .iter()
                    .map(|dir| dir.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }

    /// Absolute draw via DrawList (does not alter ImGui layout).
    pub fn draw_key_at(
        &self,
        ui: &Ui,
        key: &str,
        pos: [f32; 2],
        size: f32,
        tint: ImColor32,
    ) -> bool {
        let Some(tex_id) = self.textures.get(key) else {
            return false;
        };
        let draw = ui.get_window_draw_list();
        draw.add_image(*tex_id, pos, [pos[0] + size, pos[1] + size])
            .col(tint)
            .build();
        true
    }
}

impl Default for IconAtlas {
    fn default() -> Self {
        Self::new()
    }
}

/// hudhook uploads a single mip (`MaxLOD = 0`). Minifying a 1k PNG onto a ~64px
/// tile then aliases badly (pixelated text). Pre-filter to this edge on the CPU.
const MAX_ICON_GPU_EDGE: u32 = 256;

fn prepare_icon_rgba(image: image::RgbaImage) -> image::RgbaImage {
    let (w, h) = image.dimensions();
    let longest = w.max(h);
    if longest <= MAX_ICON_GPU_EDGE {
        return image;
    }
    let scale = MAX_ICON_GPU_EDGE as f32 / longest as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&image, nw, nh, image::imageops::FilterType::Lanczos3)
}

fn load_png_texture(
    render_ctx: &mut dyn RenderContext,
    path: &Path,
) -> Result<TextureId, Box<dyn std::error::Error>> {
    let image = prepare_icon_rgba(image::ImageReader::open(path)?.decode()?.into_rgba8());
    let width = image.width();
    let height = image.height();
    Ok(render_ctx.load_texture(image.as_raw(), width, height)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_icons_are_uploaded_unchanged() {
        let img = image::RgbaImage::new(128, 128);
        let out = prepare_icon_rgba(img);
        assert_eq!(out.dimensions(), (128, 128));
    }

    #[test]
    fn large_icons_are_downscaled_to_max_edge() {
        let img = image::RgbaImage::new(1042, 1042);
        let out = prepare_icon_rgba(img);
        assert_eq!(out.dimensions(), (MAX_ICON_GPU_EDGE, MAX_ICON_GPU_EDGE));
    }
}
