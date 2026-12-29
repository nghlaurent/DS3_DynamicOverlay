//! Read-only locale detection. Never initialize Steam or load a Steam DLL.
use std::{io::Read, path::{Path, PathBuf}};

const APP_ID: &str = "374320";
const MANIFEST: &str = "appmanifest_374320.acf";
const MAX_MANIFEST: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub language: &'static str,
    pub source: &'static str,
}

fn language(value: &str) -> &'static str {
    if value.trim().eq_ignore_ascii_case("french") || value.trim().eq_ignore_ascii_case("fr") {
        "fr"
    } else {
        "en"
    }
}

fn choose(requested: Option<&str>, detect: impl FnOnce() -> Option<(String, &'static str)>) -> Selection {
    match requested.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("fr") => Selection { language: "fr", source: "manual" },
        Some(v) if v.eq_ignore_ascii_case("en") => Selection { language: "en", source: "manual" },
        None => detected(detect()),
        Some(v) if v.eq_ignore_ascii_case("auto") => detected(detect()),
        _ => Selection { language: "en", source: "invalid setting fallback" },
    }
}

fn detected(value: Option<(String, &'static str)>) -> Selection {
    match value {
        Some((v, source)) if !v.trim().is_empty() => Selection { language: language(&v), source },
        _ => Selection { language: "en", source: "English fallback" },
    }
}

// Use only the game process's own library, after a render callback has begun.
// Old Steamworks SDKs need not export these flat functions; in that case fall back.
#[cfg(windows)]
fn steam_language() -> Option<String> {
    use std::{ffi::{c_char, c_void, CStr}, mem::transmute};
    use windows::{core::{s, w}, Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress}};
    unsafe {
        let module = GetModuleHandleW(w!("steam_api64.dll")).ok()?;
        let get_user = GetProcAddress(module, s!("SteamAPI_GetHSteamUser"))?;
        let get_apps = GetProcAddress(module, s!("SteamAPI_SteamApps_v008"))?;
        let get_language = GetProcAddress(module, s!("SteamAPI_ISteamApps_GetCurrentGameLanguage"))?;
        let get_user: unsafe extern "C" fn() -> i32 = transmute(get_user);
        let get_apps: unsafe extern "C" fn() -> *mut c_void = transmute(get_apps);
        let get_language: unsafe extern "C" fn(*mut c_void) -> *const c_char = transmute(get_language);
        if get_user() == 0 { return None; }
        let apps = get_apps();
        if apps.is_null() { return None; }
        let ptr = get_language(apps);
        if ptr.is_null() { return None; }
        let value = CStr::from_ptr(ptr).to_str().ok()?.trim();
        if value.is_empty() { None } else { Some(value.to_owned()) }
    }
}

#[cfg(not(windows))]
fn steam_language() -> Option<String> { None }

fn manifest_path(exe: &Path) -> Option<PathBuf> {
    let common = exe.ancestors().find(|p| {
        p.file_name().and_then(|v| v.to_str()).is_some_and(|v| v.eq_ignore_ascii_case("common"))
        && p.parent().and_then(Path::file_name).and_then(|v| v.to_str())
            .is_some_and(|v| v.eq_ignore_ascii_case("steamapps"))
    })?;
    Some(common.parent()?.join(MANIFEST))
}

#[derive(Debug, PartialEq, Eq)]
enum Token { Word(String), Open, Close }

// Minimal Valve KeyValues tokenizer. Quoted braces are data, not structure.
fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut out = Vec::new();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {},
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                while chars.next().is_some_and(|v| v != '\n') {}
            }
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => {
                let mut word = String::new();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            '\\' => word.push('\\'),
                            '"' => word.push('"'),
                            other => { word.push('\\'); word.push(other); },
                        },
                        other => word.push(other),
                    }
                }
                out.push(Token::Word(word));
            }
            c => {
                let mut word = String::from(c);
                while chars.peek().is_some_and(|n| !n.is_whitespace() && !matches!(*n, '{' | '}' | '"')) {
                    word.push(chars.next()?);
                }
                out.push(Token::Word(word));
            }
        }
    }
    Some(out)
}

fn manifest_language(text: &str) -> Option<(String, &'static str)> {
    let tokens = tokens(text)?;
    let mut i = 0;
    let mut path: Vec<&str> = Vec::new();
    let mut app_id = None;
    let mut user = None;
    let mut mounted = None;
    while i < tokens.len() {
        match &tokens[i] {
            Token::Close => { path.pop()?; i += 1; }
            Token::Word(key) => match tokens.get(i + 1)? {
                Token::Open => { path.push(key); i += 2; }
                Token::Word(value) => {
                    if path.len() == 1 && path[0].eq_ignore_ascii_case("AppState") && key.eq_ignore_ascii_case("appid") {
                        app_id = Some(value.as_str());
                    }
                    if path.len() == 2 && path[0].eq_ignore_ascii_case("AppState") && key.eq_ignore_ascii_case("language") {
                        if path[1].eq_ignore_ascii_case("UserConfig") { user = Some(value); }
                        if path[1].eq_ignore_ascii_case("MountedConfig") { mounted = Some(value); }
                    }
                    i += 2;
                }
                Token::Close => return None,
            },
            Token::Open => return None,
        }
    }
    if !path.is_empty() || app_id != Some(APP_ID) { return None; }
    user.filter(|v| !v.trim().is_empty()).map(|v| (v.clone(), "Steam manifest UserConfig"))
        .or_else(|| mounted.filter(|v| !v.trim().is_empty()).map(|v| (v.clone(), "Steam manifest MountedConfig")))
}

fn local_manifest() -> Option<(String, &'static str)> {
    let exe = std::env::current_exe().ok()?;
    let path = manifest_path(&exe)?;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_MANIFEST + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_MANIFEST { return None; }
    manifest_language(std::str::from_utf8(&bytes).ok()?)
}

pub(crate) fn resolve(requested: Option<&str>, allow_steam_api: bool) -> Selection {
    choose(requested, || {
        if allow_steam_api {
            if let Some(value) = steam_language() {
                return Some((value, "Steamworks GetCurrentGameLanguage"));
            }
        }
        local_manifest()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overrides_and_fallback() {
        assert_eq!(choose(Some("FR"), || panic!("manual override")).language, "fr");
        assert_eq!(choose(Some("en"), || panic!("manual override")).language, "en");
        assert_eq!(choose(Some("auto"), || Some(("french".into(), "test"))).language, "fr");
        assert_eq!(choose(None, || Some(("english".into(), "test"))).language, "en");
        assert_eq!(choose(None, || Some(("german".into(), "test"))).language, "en");
        assert_eq!(choose(Some("auto"), || None).language, "en");
        assert_eq!(choose(Some("../fr"), || panic!("invalid setting")).language, "en");
    }
    #[test]
    fn scoped_manifest_and_precedence() {
        let text = r#""AppState" {
            "appid" "374320"
            "name" "DARK SOULS III"
            "other" { "language" "german" }
            "UserConfig" { "language" "french" }
            "MountedConfig" { "language" "english" }
        }"#;
        assert_eq!(manifest_language(text), Some(("french".into(), "Steam manifest UserConfig")));
        assert_eq!(manifest_language(&text.replace(r#""UserConfig" { "language" "french" }"#, "")),
            Some(("english".into(), "Steam manifest MountedConfig")));
        assert_eq!(manifest_language(&text.replace("374320", "1234")), None);
        assert_eq!(manifest_language(&text.replace("french", "german")).unwrap().0, "german");
        assert_eq!(manifest_language(&text[..text.len()-1]), None);
        assert_eq!(manifest_language(r#""AppState" { "appid" "374320" }"#), None);
    }
    #[test]
    fn game_library_path() {
        let exe = Path::new("disk/SteamLibrary/steamapps/common/DARK SOULS III/Game/DarkSoulsIII.exe");
        assert_eq!(manifest_path(exe), Some(PathBuf::from("disk/SteamLibrary/steamapps/appmanifest_374320.acf")));
        assert_eq!(manifest_path(Path::new("other/Game/DarkSoulsIII.exe")), None);
    }
}
