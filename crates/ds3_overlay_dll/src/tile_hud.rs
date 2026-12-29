//! DS3 tile HUD using the existing upstream-compatible common layout grammar.
//! Presentation only: local font/icon loading; no direct game memory reads or game writes.
use ds3_overlay_common::{Anchor,LayoutConfig,OverlayConfig,TileDef};
use ds3_overlay_common::layout::{TilePosition,LayoutStyle};
use crate::tile_metrics::{Action,View};
use crate::fonts::{self, OverlayFontMap};
use crate::hud_window::{self, HudBounds, HudDragState};
use crate::icon_atlas::IconAtlas;
use crate::tile_render::{self, TileDrawCtx};
use hudhook::RenderContext;
use std::{io::Read,path::{Path,PathBuf},time::Instant};

const DEFAULT_LAYOUT:&str=include_str!("../../../layouts/dashboard.toml");
const FILE_LIMIT:usize=256*1024;
#[derive(Clone,PartialEq)]
struct Settings {
    path:Option<PathBuf>, default_section:Option<String>, anchor:Anchor,
    offset:[f32;2], scale:f32, text_size:f32,
}
fn finite(value:f32,default:f32,min:f32,max:f32)->f32 {
    if value.is_finite(){value.clamp(min,max)}else{default}
}
impl Settings {
    fn new(cfg:&OverlayConfig,base:&Path)->Self {
        let path=cfg.layout_file.as_deref().map(str::trim).filter(|s|!s.is_empty()).map(|s|base.join(s));
        Self{path,default_section:cfg.default_layout_section.clone(),anchor:cfg.anchor,
            offset:[finite(cfg.offset_x,0.0,0.0,8192.0),finite(cfg.offset_y,16.0,0.0,8192.0)],
            scale:finite(cfg.scale,1.0,0.25,4.0),text_size:finite(cfg.text_size,18.0,4.0,72.0)}
    }
}
fn read_bounded(path:&Path)->Result<Vec<u8>,String> {
    let mut bytes=Vec::new();
    std::fs::File::open(path).map_err(|e|e.to_string())?.take((FILE_LIMIT+1) as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>FILE_LIMIT{return Err("file exceeds 256 KiB".into());}
    Ok(bytes)
}
fn position(tile:&TileDef)->&TilePosition {
    match tile {TileDef::Metric{position,..}|TileDef::Item{position,..}|TileDef::Label{position,..}=>position}
}
fn in_range(v:f32,min:f32,max:f32)->bool {v.is_finite()&&v>=min&&v<=max}
// Old user layouts are preserved on disk; filter retired elements at load time.
fn visible_tile(tile:&TileDef)->bool {
    !matches!(tile, TileDef::Metric{metric,..}
        if metric.trim().eq_ignore_ascii_case("version") || metric.trim().eq_ignore_ascii_case("character") || metric.trim().eq_ignore_ascii_case("challenge_status"))
}
fn filter_retired_layout(l:&mut LayoutConfig)->Result<(),String> {
    let had_sections=!l.sections.is_empty();
    l.tiles.retain(visible_tile);
    // Challenge sections are supported again. Retired version/character tiles remain filtered.
    for section in &mut l.sections {section.tiles.retain(visible_tile);}
    l.sections.retain(|section|!section.tiles.is_empty());
    if had_sections && l.sections.is_empty() {
        return Err("No visible sections remain; using last valid layout".into());
    }
    Ok(())
}
fn parse_layout(bytes:&[u8])->Result<LayoutConfig,String> {
    let mut l:LayoutConfig=toml::from_str(std::str::from_utf8(bytes).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    filter_retired_layout(&mut l)?;
    // Preflight bounds before the inherited validation walks occupied cells.
    if !(1..=32).contains(&l.grid.columns)||!in_range(l.grid.unit_width(),16.0,256.0)||!in_range(l.grid.unit_height(),16.0,256.0)
        ||!in_range(l.grid.gap,0.0,32.0)||!in_range(l.grid.window_padding,0.0,64.0)||!in_range(l.grid.border_radius,0.0,32.0)
        ||!in_range(l.style.label_scale,0.1,4.0)||!in_range(l.style.value_scale,0.1,4.0)
        ||l.style.scale.is_some_and(|v|!in_range(v,0.25,4.0))||l.style.text_size.is_some_and(|v|!in_range(v,4.0,72.0))
        ||l.section_count()>16 {return Err("Grid/style/section values outside DS3 HUD limits".into());}
    let lists=std::iter::once(l.tiles.as_slice()).chain(l.sections.iter().map(|s|s.tiles.as_slice()));
    for rows in lists {
        if rows.len()>256 {return Err("Maximum 256 tiles per section".into());}
        for tile in rows {
            let p=position(tile);
            if p.col_span==0||p.row_span==0||p.col.checked_add(p.col_span).map_or(true,|v|v>l.grid.columns)
                ||p.row.checked_add(p.row_span).map_or(true,|v|v>32) {return Err("Tile outside bounded grid".into());}
        }
    }
    l.validate().map_err(|e|e.to_string())?;
    if !l.collect_equipped_refs().is_empty() || !l.collect_historic_refs().is_empty() {
        tracing::warn!("Equipped and historical lot options are not implemented in DS3");
    }
    l.sort_tiles_by_position();
    Ok(l)
}
pub struct Hud {
    cfg_path:PathBuf, settings:Settings, layout:Option<LayoutConfig>, section:usize,
    config:OverlayConfig, hotkeys:[Option<ds3_overlay_common::HotkeyBinding>;5], drag:HudDragState, panel_drag:[Option<[f32;2]>;4], fonts:OverlayFontMap, icons:IconAtlas, font_bytes:Vec<u8>,
    last_poll:Instant, seen_cfg:Option<Result<Vec<u8>,String>>, seen_layout:Option<Result<Vec<u8>,String>>,
}
impl Hud {
    pub fn new(cfg:&OverlayConfig,cfg_path:PathBuf)->Self {
        let settings=Settings::new(cfg,cfg_path.parent().unwrap_or_else(||Path::new(".")));
        let layout=if settings.path.is_some(){parse_layout(DEFAULT_LAYOUT.as_bytes()).ok()}else{None};
        let section=layout.as_ref().map(|l|l.resolve_default_section_index(settings.default_section.as_deref())).unwrap_or(0);
        let mut h=Self{cfg_path,settings,layout,section,config:cfg.clone(),hotkeys:crate::port_hotkey::bindings(cfg),drag:HudDragState::default(),panel_drag:[None;4],fonts:OverlayFontMap::default(),icons:IconAtlas::new(),font_bytes:Vec::new(),last_poll:Instant::now(),seen_cfg:None,seen_layout:None};
        h.reload_layout(true);h
    }
    pub(crate) fn config(&self)->&OverlayConfig {&self.config}
    pub(crate) fn challenge_config(&self)->&ds3_overlay_common::ChallengeConfig {&self.config.challenge}
    pub(crate) fn challenge_flag(&self)->Option<u32> {self.config.challenge.enabled.then_some(self.config.challenge.start_flag)}
    pub(crate) fn challenge_pb_source(&self)->(String,ds3_overlay_common::PbDirection) {self.layout.as_ref().map(|l|l.pb_source()).unwrap_or_else(||("bosses".into(),ds3_overlay_common::PbDirection::Max))}
    pub(crate) fn boss_locale(&self)->Option<&str> {self.config.boss_locale.as_deref()}
    pub(crate) fn checks_panel_scope(&self)->ds3_overlay_common::BossPanelScope {self.config.checks_panel_scope}
    pub(crate) fn boss_panel_scope(&self)->ds3_overlay_common::BossPanelScope { self.config.boss_panel_scope }
    pub fn pressed(&self,ui:&imgui::Ui,index:usize)->bool {crate::port_hotkey::pressed(ui,self.hotkeys[index])}
    pub fn active(&self)->bool {self.layout.is_some() && self.settings.path.is_some()}
    pub fn section_name(&self)->Option<&str> {self.layout.as_ref()?.section_name(self.section)}
    pub fn cycle(&mut self) {
        if let Some(layout)=&self.layout {
            let n=layout.section_count();if n>0 {self.section=(self.section+1)%n;}
        }
    }
    pub fn show_minimal(&mut self) {
        if let Some(layout)=&self.layout {
            if self.section_name()!=Some("minimalist") {
                self.section=layout.section_index("minimalist").unwrap_or(0);
            }
        }
    }
    fn reload_layout(&mut self,reset:bool) {
        let Some(path)=self.settings.path.as_deref() else {self.layout=None;self.seen_layout=None;return;};
        let data=read_bounded(path);
        if self.seen_layout.as_ref()==Some(&data) {
            if reset {if let Some(l)=&self.layout {self.section=l.resolve_default_section_index(self.settings.default_section.as_deref());}}
            return;
        }
        let previous=if reset{None}else{self.section_name().map(str::to_owned)};
        match &data {
            Ok(raw)=>match parse_layout(raw) {
                Ok(l)=>{
                    self.section=previous.as_deref().and_then(|s|l.section_index(s)).unwrap_or_else(||l.resolve_default_section_index(self.settings.default_section.as_deref()));
                    tracing::info!(?path,"Tile layout loaded");
                    self.layout=Some(l);
                }
                Err(e)=>tracing::warn!(?path,%e,"Invalid tile layout; keeping last good layout"),
            },
            Err(e)=>tracing::warn!(?path,%e,"Tile layout unavailable; keeping last good layout"),
        }
        if self.layout.is_none(){self.layout=parse_layout(DEFAULT_LAYOUT.as_bytes()).ok();self.section=0;}
        self.seen_layout=Some(data);
    }
    pub fn poll(&mut self) {
        if self.last_poll.elapsed().as_millis()<2000{return;}
        self.last_poll=Instant::now();
        let data=read_bounded(&self.cfg_path);
        let mut reset=false;
        if self.seen_cfg.as_ref()!=Some(&data) {
            match &data {
                Ok(raw)=>match std::str::from_utf8(raw).map_err(|e|e.to_string()).and_then(|s|toml::from_str::<OverlayConfig>(s).map_err(|e|e.to_string())) {
                    Ok(mut cfg)=>{
                        cfg.validate_and_clamp();
                        let settings=Settings::new(&cfg,self.cfg_path.parent().unwrap_or_else(||Path::new(".")));
                        reset=settings.default_section!=self.settings.default_section||settings.path!=self.settings.path;
                        if settings.path!=self.settings.path {self.seen_layout=None;}
                        if settings.anchor!=self.settings.anchor||settings.offset!=self.settings.offset||cfg.boss_panel_layout!=self.config.boss_panel_layout||cfg.checks_panel_layout!=self.config.checks_panel_layout||cfg.real_boss_panel_layout!=self.config.real_boss_panel_layout {self.panel_drag=[None;4];}
                        self.settings=settings;
                        self.hotkeys=crate::port_hotkey::bindings(&cfg);
                        self.config=cfg;
                    }
                    Err(e)=>tracing::warn!(%e,"Invalid overlay config; preserving HUD settings"),
                },
                Err(e)=>tracing::warn!(%e,"Overlay config unavailable; preserving HUD settings"),
            }
            self.seen_cfg=Some(data);
        }
        self.reload_layout(reset);
    }
    pub fn initialize(&mut self,ctx:&mut imgui::Context,render_ctx:&mut dyn RenderContext,goods:&crate::trackers::ItemCatalog) {
        let style=self.layout.as_ref().map(|l|l.style.clone()).unwrap_or_default();
        let specs=self.layout.as_ref().map(|l|l.collect_font_specs()).unwrap_or_default();
        self.fonts=fonts::setup_overlay_fonts(ctx,&mut self.font_bytes,&self.config,&style,&specs);
        let base=self.cfg_path.parent().unwrap_or_else(||Path::new("."));
        let dirs=[ds3_overlay_common::config::resolve_configured_path(self.config.icons_dir.as_deref().map(Path::new),base),self.config.plugins.directory(base).join("icons")];
        let mut keys=self.layout.as_ref().map(|l|l.collect_icon_keys()).unwrap_or_default();
        keys.extend(goods.icon_keys());keys.push(crate::tile_metrics::GESTURE_KEY.to_owned());keys.sort();keys.dedup();
        self.icons.load_keys(render_ctx,&dirs,&keys,self.config.use_item_icons);
        ctx.io_mut().config_windows_move_from_title_bar_only=false;
        let imgui_style=ctx.style_mut();
        imgui_style.window_rounding=6.0;
        imgui_style.frame_rounding=4.0;
    }
    fn render_config(&self,ui:&imgui::Ui,layout:&LayoutConfig,tiles:&[TileDef])->(OverlayConfig,LayoutStyle) {
        let mut cfg=self.config.clone();
        cfg.scale=self.settings.scale;cfg.text_size=self.settings.text_size;
        let mut style=layout.style.clone();
        let initial=style.effective_scale(&cfg);
        let nominal=layout.grid_pixel_size_for(tiles,initial);
        let display=ui.io().display_size;
        let scale=initial*(1.0f32.min(display[0]/nominal[0].max(1.0)).min(display[1]/nominal[1].max(1.0)));
        style.scale=Some(scale.max(0.01));
        cfg.offset_x=self.settings.offset[0];cfg.offset_y=self.settings.offset[1];cfg.scale=self.settings.scale;cfg.text_size=self.settings.text_size;
        (cfg,style)
    }
    pub fn render(&mut self,ui:&imgui::Ui,view:&View<'_>,_colors:&crate::layout::Colors)->Option<Action> {
        let original=self.layout.as_ref()?;
        let tiles=original.tiles_for_section(self.section);
        if tiles.is_empty() || ui.io().display_size.iter().any(|v|!v.is_finite()||*v<24.0){return None;}
        let (cfg,style)=self.render_config(ui,original,tiles);
        let layout=original;
        let scale=style.effective_scale(&cfg);
        let size=layout.grid_pixel_size_for(tiles,scale);
        let pad=layout.grid.window_padding*scale;
        let margin=LayoutConfig::tile_grid_margin(scale);
        self.drag.sync_anchor(&cfg);
        if let Some(pos)=self.drag.pos.as_mut(){for i in 0..2{pos[i]=pos[i].clamp(0.0,(ui.io().display_size[i]-size[i]).max(0.0));}}
        let placement=hud_window::hud_window_placement(ui,&cfg,&self.drag,scale);
        let mut window=ui.window("##ds3_overlay_hud").flags(hud_window::hud_window_flags(true)).position(placement.pos,placement.condition);
        if let Some(pivot)=placement.pivot {window=window.position_pivot(pivot);}
        let _font=self.fonts.id_for(ui,None).map(|id|ui.push_font(id));
        let _border=hud_window::suppress_imgui_window_border(ui);
        let _pad=ui.push_style_var(imgui::StyleVar::WindowPadding([pad,pad]));
        let _spacing=ui.push_style_var(imgui::StyleVar::ItemSpacing([0.0,0.0]));
        let _round=ui.push_style_var(imgui::StyleVar::WindowRounding(layout.grid.border_radius*scale));
        let _bg=ui.push_style_color(imgui::StyleColor::WindowBg,style.window_bg_rgba_f32());
        let mut action=None;
        window.bg_alpha(style.window_bg_alpha()).size(size,imgui::Condition::Always).build(||{
            ui.set_window_font_scale(fonts::overlay_font_scale(&cfg,&style));
            let cursor=ui.cursor_screen_pos();
            let origin=[cursor[0]+margin,cursor[1]+margin];
            ui.dummy([(size[0]-pad*2.0).max(1.0),(size[1]-pad*2.0).max(1.0)]);
            let _clip=hud_window::push_window_outer_clip(ui);
            // Upstream layout_engine dispatch, DS3 metric adapter.
            for tile in tiles {
                let _font=self.fonts.id_for(ui,tile.font()).map(|id|ui.push_font(id));
                let p=position(tile);
                let a=layout.tile_origin(p.col,p.row,scale);
                let pos=[origin[0]+a[0],origin[1]+a[1]];
                let size=layout.tile_size(p.col_span,p.row_span,scale);
                let ctx=TileDrawCtx{ui,pos,size,style:&style,config:&cfg,atlas:Some(&self.icons),radius:layout.grid.border_radius*scale,show_border:p.show_border};
                let click=match tile {
                    TileDef::Metric{metric,label,show_max,max,icon,..}=>{
                        let reading=view.metric(metric);
                        let (value,complete)=reading.display_metric(metric,view.snapshot.player_ptr.is_some(),*show_max,*max);
                        let label=if label.is_empty() && !icon.as_deref().is_some_and(|k|self.icons.has(k)){reading.label.as_str()}else{label.as_str()};
                        tile_render::draw_metric_tile(&ctx,label,&value,complete,icon.as_deref());
                        reading.action
                    }
                    TileDef::Item{good_key,icon,..}=>{
                        let reading=view.item(good_key);
                        let (value,complete)=reading.display_item(view.hide_unavailable_item(good_key));
                        let row=view.items.lookup(good_key).map(|(_,r)|r);
                        let raw=row.map(|r|format!("0x{:08X}",r.id));
                        let explicit=icon.as_deref().map(str::trim).filter(|s|!s.is_empty());
                        let registered=row.and_then(|r|r.icon_key());
                        let icon_key=explicit.or_else(||registered.filter(|k|self.icons.has(k)))
                            .or_else(||self.icons.has(good_key).then_some(good_key.as_str()))
                            .or_else(||raw.as_deref().filter(|k|self.icons.has(k)))
                            .or(registered).unwrap_or(good_key.as_str());
                        tile_render::draw_ds3_item_tile(&ctx,icon_key,&reading.label,&value,complete,reading.value.is_some(),complete||matches!(reading.value.as_deref(),Some("Owned"|"Owned (?)"))||reading.value.as_deref().and_then(|v|v.parse::<u32>().ok()).is_some_and(|v|v>0));
                        reading.action
                    }
                    TileDef::Label{label,icon,..}=>{tile_render::draw_label_tile(&ctx,label,icon.as_deref());None}
                };
                if let Some(click)=click {
                    // Hit rectangle without overlapping ImGui text widgets or preventing native window dragging.
                    let mouse=ui.io().mouse_pos;
                    if ui.is_window_hovered() && mouse[0]>=pos[0] && mouse[0]<pos[0]+size[0] && mouse[1]>=pos[1] && mouse[1]<pos[1]+size[1] && ui.is_mouse_clicked(imgui::MouseButton::Right) {
                        action=Some(click);
                    }
                }
            }
            if ui.is_window_hovered()&&ui.is_mouse_dragging(imgui::MouseButton::Left){self.drag.capture_pos(ui);}
            hud_window::draw_window_border(ui,&style,layout.grid.border_radius*scale,scale);
        });
        action
    }
    pub fn render_detail(&mut self,ui:&imgui::Ui,name:&str,legacy:&crate::layout::WindowLayout,kind:crate::port_panel::Kind,body:impl FnOnce()) {
        let Some(layout)=self.layout.as_ref().filter(|_|self.active()) else {
            if crate::port_panel::configured_layout(kind,&self.config).is_some(){
                crate::port_panel::render(ui,name,kind,&self.config,&LayoutStyle::default(),None,0.0,&mut self.panel_drag[kind.index()],body);
            }else{legacy.render_with_title(ui,name,kind.show_title(),body);}
            return;
        };
        let tiles=layout.tiles_for_section(self.section);
        let (cfg,style)=self.render_config(ui,layout,tiles);
        let scale=style.effective_scale(&cfg);
        let size=layout.grid_pixel_size_for(tiles,scale);
        let place=hud_window::hud_window_placement(ui,&cfg,&self.drag,scale);
        let pos=hud_window::top_left_from_placement(place.pos,place.pivot.unwrap_or([0.0,0.0]),size);
        let _font=self.fonts.id_for(ui,None).map(|id|ui.push_font(id));
        crate::port_panel::render(ui,name,kind,&cfg,&style,Some(HudBounds{pos,size}),layout.grid.border_radius,&mut self.panel_drag[kind.index()],body);
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn default_sections_valid(){let l=parse_layout(DEFAULT_LAYOUT.as_bytes()).unwrap();assert_eq!(l.section_names(),vec!["minimalist","extended"]);}
    #[test] fn dashboard_contains_nine_ring_tiles(){let l=parse_layout(DEFAULT_LAYOUT.as_bytes()).unwrap();let refs=l.collect_data_refs();for key in ["calamity_ring","skull_ring","carthus_bloodring","dusk_crown_ring","prisoner_s_chain","magic_clutch_ring","fire_clutch_ring","lightning_clutch_ring","dark_clutch_ring"] {assert!(refs.iter().any(|r|r.as_str()==key),"{key}");}}
    #[test] fn retired_challenge_status_filtered(){
        let l=parse_layout(b"[[section]]\nname=\"challenge\"\n[[section.tile]]\nkind=\"metric\"\nmetric=\"challenge_status\"\ncol=0\nrow=0\n[[section.tile]]\nkind=\"metric\"\nmetric=\"nbtries\"\ncol=1\nrow=0").unwrap();
        assert_eq!(l.collect_data_refs(),vec!["nbtries".to_string()]);
        assert_eq!(l.section_names(),vec!["challenge"]);
    }
    #[test] fn old_sections_and_metrics_filtered() {
        let l=parse_layout(br#"
[[section]]
name="minimalist"
[[section.tile]]
kind="metric"
metric="version"
col=0
row=0
[[section.tile]]
kind="metric"
metric="igt"
col=1
row=0
[[section]]
name="extended"
[[section.tile]]
kind="metric"
metric="character"
col=0
row=0
[[section.tile]]
kind="metric"
metric="bosses"
col=1
row=0
[[section]]
name="challenge"
[[section.tile]]
kind="metric"
metric="deaths"
col=0
row=0
"#).unwrap();
        assert_eq!(l.section_names(), vec!["minimalist","extended","challenge"]);
        assert_eq!(l.collect_data_refs(),vec!["igt".to_string(),"bosses".to_string(),"deaths".to_string()]);
    }
    #[test] fn reject_huge_and_overlap(){
        assert!(parse_layout(b"[[tile]]\nkind='label'\ncol=0\nrow=4294967295\nlabel='X'").is_err());
        assert!(parse_layout(b"[[tile]]\nkind='label'\ncol=0\nrow=0\nlabel='X'\n[[tile]]\nkind='label'\ncol=0\nrow=0\nlabel='Y'").is_err());
    }
}
