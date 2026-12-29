// Port of the panel layout from Sully / ER_DynamicOverlay (AGPL-3.0).
// The contents come from DS3 trackers, not Elden Ring region detection.
use ds3_overlay_common::{OverlayConfig,layout::LayoutStyle,parse_panel_layout,resolve_panel_rect,PanelRect};
use crate::{fonts::overlay_font_scale,hud_window::{draw_window_border,suppress_imgui_window_border,HudBounds,top_left_from_placement}};
use imgui::{Ui,Condition,StyleColor,WindowFlags};

#[derive(Clone,Copy)]
pub enum Kind { Bosses,Items,Plugins,RealBosses }
impl Kind {pub fn show_title(self)->bool {matches!(self,Self::Plugins)} pub fn index(self)->usize {match self{Self::Bosses=>0,Self::Items=>1,Self::Plugins=>2,Self::RealBosses=>3}}}

pub(crate) fn configured_layout(kind:Kind,config:&OverlayConfig)->Option<[f32;4]>{
    let raw=match kind {
        Kind::Bosses=>config.boss_panel_layout.as_deref(),
        Kind::Items|Kind::Plugins=>config.checks_panel_layout.as_deref(),
        Kind::RealBosses=>config.real_boss_panel_layout.as_deref(),
    };
    raw.and_then(parse_panel_layout)
}

pub fn render(ui:&Ui,name:&str,kind:Kind,config:&OverlayConfig,style:&LayoutStyle,hud:Option<HudBounds>,radius:f32,drag:&mut Option<[f32;2]>,body:impl FnOnce()) {
    let viewport=ui.io().display_size;
    if viewport.iter().any(|v|!v.is_finite()||*v<24.0){return;}
    let explicit=configured_layout(kind,config);
    let scale=style.effective_scale(config);
    let PanelRect{pos,size,pivot}=resolve_panel_rect(viewport,explicit.unwrap_or([-5.0,10.0,0.25,0.92]));
    let mut size=[size[0].max(120.0).min(viewport[0]),size[1].max(80.0).min(viewport[1])];
    let mut pos=top_left_from_placement(pos,pivot,size);
    if let Some(hud)=hud.filter(|_|explicit.is_none()) {
        let gap=8.0*scale;
        let below=hud.pos[1]+hud.size[1]+gap;
        if below+80.0<=viewport[1] {
            let shift=(below-pos[1]).max(0.0);
            pos[1]+=shift;
            size[1]=(size[1]-shift).max(80.0);
        } else if hud.pos[1]>=80.0+gap {
            size[1]=size[1].min(hud.pos[1]-gap);
            pos[1]=(hud.pos[1]-gap-size[1]).max(0.0);
        }
    }
    if let Some(saved)=*drag {pos=saved;}
    for i in 0..2 {pos[i]=pos[i].clamp(0.0,(viewport[i]-size[i]).max(0.0));}
    let _native=suppress_imgui_window_border(ui);
    let _bg=ui.push_style_color(StyleColor::WindowBg,style.window_bg_rgba_f32());
    let _round=ui.push_style_var(imgui::StyleVar::WindowRounding(radius*scale));
    let mut flags=WindowFlags::NO_COLLAPSE|WindowFlags::NO_FOCUS_ON_APPEARING|WindowFlags::NO_NAV|WindowFlags::NO_RESIZE;
    if !kind.show_title() {flags|=WindowFlags::NO_TITLE_BAR;}
    ui.window(name).flags(flags)
        .position(pos,Condition::Always).size(size,Condition::Always).bg_alpha(style.window_bg_alpha())
        .build(||{
            ui.set_window_font_scale(overlay_font_scale(config,style));
            if ui.is_window_hovered()&&ui.is_mouse_dragging(imgui::MouseButton::Left){*drag=Some(ui.window_pos());}
            body();
            draw_window_border(ui,style,radius*scale,scale);
        });
}


#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn independent_panel_placement(){
        let cfg=OverlayConfig{
            boss_panel_layout:Some("32, 120, 480, 900".into()),
            checks_panel_layout:Some("5, 10, 25%, 92%".into()),
            real_boss_panel_layout:Some("75%, 8%, 22%, 45%".into()),
            ..Default::default()
        };
        let viewport=[1920.0,1080.0];
        let boss=resolve_panel_rect(viewport,configured_layout(Kind::Bosses,&cfg).unwrap());
        let checks=resolve_panel_rect(viewport,configured_layout(Kind::Items,&cfg).unwrap());
        let real=resolve_panel_rect(viewport,configured_layout(Kind::RealBosses,&cfg).unwrap());
        assert_eq!(boss.pos,[32.0,120.0]);
        assert_eq!(checks.pos,[5.0,10.0]);
        assert_eq!(real.pos,[1440.0,86.4]);
    }
}
