// Adapted from Sully / ER_DynamicOverlay (AGPL-3.0).
use ds3_overlay_common::{OverlayConfig,HotkeyBinding,OverlayKey,parse_hotkey};
use imgui::Key;
pub fn bindings(cfg:&OverlayConfig)->[Option<HotkeyBinding>;5] {
    [&cfg.checks_panel_hotkey,&cfg.boss_panel_hotkey,&cfg.layout_section_hotkey,&cfg.hide_all_hotkey,&cfg.real_bosses_panel_hotkey].map(|raw|{
        let parsed=raw.as_deref().and_then(parse_hotkey);
        if raw.as_deref().is_some_and(|s|!s.trim().is_empty()) && parsed.is_none(){tracing::warn!(?raw,"Invalid overlay hotkey");}
        parsed
    })
}
pub fn pressed(ui:&imgui::Ui,hotkey:Option<HotkeyBinding>)->bool {
    hotkey.is_some_and(|hk|modifiers_match(ui,hk)&&ui.is_key_pressed_no_repeat(overlay_key_to_imgui(hk.key)))
}
fn modifiers_match(ui: &imgui::Ui, hk: HotkeyBinding) -> bool {
    let io = ui.io();
    io.key_ctrl == hk.ctrl && io.key_alt == hk.alt && io.key_shift == hk.shift
}

fn overlay_key_to_imgui(key: OverlayKey) -> Key {
    match key {
        OverlayKey::F1 => Key::F1,
        OverlayKey::F2 => Key::F2,
        OverlayKey::F3 => Key::F3,
        OverlayKey::F4 => Key::F4,
        OverlayKey::F5 => Key::F5,
        OverlayKey::F6 => Key::F6,
        OverlayKey::F7 => Key::F7,
        OverlayKey::F8 => Key::F8,
        OverlayKey::F9 => Key::F9,
        OverlayKey::F10 => Key::F10,
        OverlayKey::F11 => Key::F11,
        OverlayKey::F12 => Key::F12,
        OverlayKey::A => Key::A,
        OverlayKey::B => Key::B,
        OverlayKey::C => Key::C,
        OverlayKey::D => Key::D,
        OverlayKey::E => Key::E,
        OverlayKey::F => Key::F,
        OverlayKey::G => Key::G,
        OverlayKey::H => Key::H,
        OverlayKey::I => Key::I,
        OverlayKey::J => Key::J,
        OverlayKey::K => Key::K,
        OverlayKey::L => Key::L,
        OverlayKey::M => Key::M,
        OverlayKey::N => Key::N,
        OverlayKey::O => Key::O,
        OverlayKey::P => Key::P,
        OverlayKey::Q => Key::Q,
        OverlayKey::R => Key::R,
        OverlayKey::S => Key::S,
        OverlayKey::T => Key::T,
        OverlayKey::U => Key::U,
        OverlayKey::V => Key::V,
        OverlayKey::W => Key::W,
        OverlayKey::X => Key::X,
        OverlayKey::Y => Key::Y,
        OverlayKey::Z => Key::Z,
        OverlayKey::Key0 => Key::Alpha0,
        OverlayKey::Key1 => Key::Alpha1,
        OverlayKey::Key2 => Key::Alpha2,
        OverlayKey::Key3 => Key::Alpha3,
        OverlayKey::Key4 => Key::Alpha4,
        OverlayKey::Key5 => Key::Alpha5,
        OverlayKey::Key6 => Key::Alpha6,
        OverlayKey::Key7 => Key::Alpha7,
        OverlayKey::Key8 => Key::Alpha8,
        OverlayKey::Key9 => Key::Alpha9,
        OverlayKey::GraveAccent => Key::GraveAccent,
        OverlayKey::Minus => Key::Minus,
        OverlayKey::Equal => Key::Equal,
        OverlayKey::LeftBracket => Key::LeftBracket,
        OverlayKey::RightBracket => Key::RightBracket,
        OverlayKey::Backslash => Key::Backslash,
        OverlayKey::Semicolon => Key::Semicolon,
        OverlayKey::Apostrophe => Key::Apostrophe,
        OverlayKey::Comma => Key::Comma,
        OverlayKey::Period => Key::Period,
        OverlayKey::Slash => Key::Slash,
    }
}

