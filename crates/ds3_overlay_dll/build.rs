//! Stage the runtime files alongside the DLL using Cargo's conventional
//! target/profile output layout. No external build dependencies.
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

const DIRECTORIES: [&str; 3] = ["assets", "layouts", "tables"];
const CONFIG: &str = "ds3_overlay.toml";
// The goods catalog is embedded by tables.rs; it is not shipped externally.
const EMBEDDED_GOODS: &str = "tables/goods.toml";

fn main() -> io::Result<()> {
    let manifest = required_path("CARGO_MANIFEST_DIR")?;
    let workspace = manifest
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| invalid("Cannot locate DS3 workspace root"))?;
    let out = required_path("OUT_DIR")?;
    let destination = artifact_dir(&out)?;
    stage(workspace, destination)?;
    stage_companion(workspace,destination)
}

// A plain Cargo build has no per-binary output subdirectory. Build just the
// extractor binary with a separate target dir so there is no recursive target
// lock or DLL build-script dependency cycle. The outer build uses its library
// dependency normally. Only the two finished MSVC artifacts are staged.
fn stage_companion(workspace:&Path,destination:&Path)->io::Result<()>{
    if env::var("CARGO_CFG_TARGET_OS").ok().as_deref()!=Some("windows"){return Ok(());}
    if env::var("CARGO_CFG_TARGET_ENV").ok().as_deref()!=Some("msvc"){
        return Err(invalid("The companion PDB build requires a Windows MSVC Rust target"));
    }
    let source=workspace.join("companion/ds3_checks_extractor");
    watch(&source);
    watch(&workspace.join("Cargo.toml"));
    watch(&workspace.join("Cargo.lock"));
    let target=env::var("TARGET").map_err(|e|invalid(e.to_string()))?;
    let profile_dir=destination.file_name().and_then(|v|v.to_str()).ok_or_else(||invalid("Invalid profile directory"))?;
    let profile=if profile_dir=="debug"{"dev"}else{profile_dir};
    // Keep the child Cargo cache outside the profile/build/<hash>/out tree.
    // MSVC may fail to create output files when the nested path exceeds MAX_PATH.
    let nested=companion_target_dir(destination,&target)?;
    // Avoid inheriting the outer Cargo jobserver tokens: the child owns its own
    // target lock and can run even if the outer compile uses every token.
    let status=std::process::Command::new(required_path("CARGO")?)
        .current_dir(workspace)
        .arg("build").arg("--locked").arg("--package").arg("ds3_checks_extractor")
        .arg("--bin").arg("ds3_checks_extractor")
        .arg("--target").arg(&target).arg("--profile").arg(profile)
        .arg("--target-dir").arg(&nested).arg("--jobs").arg("1")
        .env("CARGO_BUILD_BUILD_DIR",&nested)
        .env_remove("CARGO_MAKEFLAGS").env_remove("MAKEFLAGS").env_remove("MFLAGS")
        .status()?;
    if !status.success(){
        return Err(invalid(format!("Companion Cargo build failed: {status} (target: {}). If MSVC reports LNK1104 for a long output path, use a short project path or Cargo target directory.",nested.display())));
    }
    let artifacts=nested.join(&target).join(profile_dir);
    let companion=destination.join("companion");
    fs::create_dir_all(&companion)?;
    for file in ["ds3_checks_extractor.exe","ds3_checks_extractor.pdb"]{
        if !artifacts.join(file).is_file(){
            return Err(invalid(format!("Expected MSVC companion artifact missing: {}",artifacts.join(file).display())));
        }
    }
    for file in ["ds3_checks_extractor.exe","ds3_checks_extractor.pdb"]{
        let target=companion.join(file);
        watch(&target);
        let source=artifacts.join(file);
        if fs::read(&target).ok().as_deref()!=Some(fs::read(&source)?.as_slice()){
            fs::copy(source,target)?;
        }
    }
    Ok(())
}

// Native layout: <target-dir>/<profile>; explicit target layout:
// <target-dir>/<triple>/<profile>. Keep the independent child target at
// <target-dir>/companion-build for both, preserving custom --target-dir.
fn companion_target_dir(destination:&Path,target:&str)->io::Result<PathBuf>{
    let parent=destination.parent().ok_or_else(||invalid("Missing Cargo target directory"))?;
    let root=if parent.file_name().and_then(|v|v.to_str())==Some(target) {
        parent.parent().ok_or_else(||invalid("Missing Cargo target root"))?
    } else {parent};
    Ok(root.join("companion-build"))
}

fn required_path(name: &str) -> io::Result<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| invalid(format!("Missing Cargo environment variable {name}")))
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message.into())
}

// Cargo normally provides <target>[/<triple>]/<profile>/build/<hash>/out.
// Deriving the profile directory from OUT_DIR also supports --target-dir
// and --target, rather than assuming a literal target/release path.
fn artifact_dir(out: &Path) -> io::Result<&Path> {
    if !out.is_absolute() || out.file_name().and_then(|n| n.to_str()) != Some("out") {
        return Err(invalid(format!("Unexpected Cargo OUT_DIR: {}", out.display())));
    }
    let package = out.parent().ok_or_else(|| invalid("Missing build package directory"))?;
    let build = package.parent().ok_or_else(|| invalid("Missing build directory"))?;
    if build.file_name().and_then(|n| n.to_str()) != Some("build")
        || !package.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("ds3_overlay_dll-"))
    {
        return Err(invalid(format!("Unsupported Cargo OUT_DIR layout: {}", out.display())));
    }
    build.parent().ok_or_else(|| invalid("Missing Cargo profile directory"))
}

fn watch(path: &Path) {
    println!("cargo:rerun-if-changed={}", path.display());
}

fn stage(workspace: &Path, destination: &Path) -> io::Result<()> {
    // Recursion on source directories also detects newly added files.
    let embedded_goods = workspace.join(EMBEDDED_GOODS);
    for name in DIRECTORIES {
        let source = workspace.join(name);
        watch(&source);
        copy_tree(&source, &destination.join(name), &embedded_goods)?;
    }
    let source = workspace.join(CONFIG);
    watch(&source);
    copy_missing(&source, &destination.join(CONFIG))?;
    stage_editor(workspace,destination)
}

// The source editor stays modular; packaged HTML has CSS and all four scripts
// embedded in the same order. No Node, Python or web dependency at build time.
fn bundle_editor(workspace:&Path)->io::Result<String>{
    let template=workspace.join("layout_editor.html");
    let assets=workspace.join("layout_editor_assets");
    watch(&template);watch(&assets);
    let mut html=fs::read_to_string(&template)?;
    let mut parts=vec![("style.css", "style")];
    parts.extend(["catalog.js","i18n.js","color_picker.js","app.js"].map(|name|(name,"script")));
    for (name,tag) in parts {
        let path=assets.join(name);
        watch(&path);
        let source=fs::read_to_string(&path)?;
        let attribute=if tag=="style"{"href"}else{"src"};
        let needle=format!("{attribute}=\"layout_editor_assets/{name}");
        let at=html.find(&needle).ok_or_else(||invalid(format!("Missing editor asset reference: {name}")))?;
        if html[at+needle.len()..].contains(&needle){return Err(invalid(format!("Duplicate editor asset reference: {name}")));}
        let start=html[..at].rfind('<').ok_or_else(||invalid("Invalid editor asset tag"))?;
        let end=if tag=="style"{
            at+html[at..].find('>').ok_or_else(||invalid("Unclosed stylesheet tag"))?+1
        }else{
            at+html[at..].find("</script>").ok_or_else(||invalid("Unclosed script tag"))?+"</script>".len()
        };
        let closing=format!("</{tag}");
        if source.to_ascii_lowercase().contains(&closing){return Err(invalid(format!("Unsafe closing HTML tag in {name}")));}
        html.replace_range(start..end,&format!("<{tag} data-source=\"{name}\">\n{source}\n</{tag}>"));
    }
    Ok(html)
}

fn stage_editor(workspace:&Path,destination:&Path)->io::Result<()>{
    let html=bundle_editor(workspace)?;
    let target=destination.join("layout_editor.html");
    watch(&target);
    if fs::read_to_string(&target).ok().as_deref()!=Some(html.as_str()){
        fs::write(&target,html)?;
    }
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path, excluded: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    // Watch directories even when empty, so deleting one can trigger restaging.
    watch(destination);
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        if entry.path().as_path() == excluded { continue; }
        let kind = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target, excluded)?;
        } else if kind.is_file() {
            copy_missing(&entry.path(), &target)?;
        } else {
            return Err(invalid(format!("Unsupported source entry: {}", entry.path().display())));
        }
    }
    Ok(())
}

fn copy_missing(source: &Path, destination: &Path) -> io::Result<()> {
    // Watch the copy: if a required runtime file is removed, a later Cargo
    // invocation can re-run staging even when Rust sources are unchanged.
    watch(destination);
    let mut input = File::open(source)?;
    let mut output = match OpenOptions::new().write(true).create_new(true).open(destination) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists && destination.is_file() => {
            // Preserve user-edited TOML, custom tables, layouts and PNGs.
            return Ok(());
        }
        Err(e) => {
            return Err(io::Error::new(e.kind(), format!("Cannot stage {}: {e}", destination.display())));
        }
    };
    if let Err(e) = io::copy(&mut input, &mut output).and_then(|_| output.sync_all()) {
        // Remove only the new, incomplete file that this invocation created.
        drop(output);
        let _ = fs::remove_file(destination);
        return Err(io::Error::new(e.kind(), format!("Cannot copy {} to {}: {e}", source.display(), destination.display())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let root = env::temp_dir().join(format!("ds3-stage-{}-{time}", std::process::id()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn resolves_native_and_explicit_target_profiles() {
        let tmp = Temp::new();
        for relative in ["target/release", "target/debug", "custom/x86_64-pc-windows-msvc/release"] {
            let profile = tmp.0.join(relative);
            let out = profile.join("build").join("ds3_overlay_dll-1234").join("out");
            assert_eq!(artifact_dir(&out).unwrap(), profile.as_path());
        }
        assert!(artifact_dir(&tmp.0.join("wrong/out")).is_err());
    }

    #[test]
    fn companion_target_uses_short_independent_root() {
        let tmp = Temp::new();
        let triple = "x86_64-pc-windows-msvc";
        for relative in ["target/release", "target/debug", "target/x86_64-pc-windows-msvc/release"] {
            let profile = tmp.0.join(relative);
            let nested = companion_target_dir(&profile,triple).unwrap();
            assert_eq!(nested,tmp.0.join("target/companion-build"));
            assert!(!nested.starts_with(&profile));
        }
        let custom = tmp.0.join("custom/x86_64-pc-windows-msvc/release");
        assert_eq!(companion_target_dir(&custom,triple).unwrap(),tmp.0.join("custom/companion-build"));
    }

    #[test]
    fn stages_nested_files_restores_missing_and_preserves_existing() {
        let tmp = Temp::new();
        let source = tmp.0.join("source");
        let target = tmp.0.join("target/release");
        for name in ["assets/icons", "assets/fonts/empty", "layouts", "tables/en", "tables/fr"] {
            fs::create_dir_all(source.join(name)).unwrap();
        }
        let files = [
            ("assets/icons/estus.png", "icon"),
            ("layouts/dashboard.toml", "layout"),
            ("tables/en/bosses.toml", "en"),
            ("tables/fr/bosses.toml", "fr"),
            (CONFIG, "config"),
        ];
        for (name, value) in files { fs::write(source.join(name), value).unwrap(); }
        fs::write(source.join(EMBEDDED_GOODS), "embedded goods").unwrap();
        let editor_assets=source.join("layout_editor_assets");
        fs::create_dir_all(&editor_assets).unwrap();
        let mut template=String::from("<link rel=\"stylesheet\" href=\"layout_editor_assets/style.css?v=1\" />");
        fs::write(editor_assets.join("style.css"),"body{}").unwrap();
        for name in ["catalog.js","i18n.js","color_picker.js","app.js"]{
            template.push_str(&format!("<script src=\"layout_editor_assets/{name}?v=1\"></script>"));
            fs::write(editor_assets.join(name),format!("// {name}")).unwrap();
        }
        fs::write(source.join("layout_editor.html"),template).unwrap();
        fs::create_dir_all(&target).unwrap();
        stage(&source, &target).unwrap();
        assert!(!target.join(EMBEDDED_GOODS).exists());
        let built=fs::read_to_string(target.join("layout_editor.html")).unwrap();
        assert!(built.contains("<style data-source=\"style.css\">")&&built.contains("<script data-source=\"app.js\">"));
        assert!(!built.contains("layout_editor_assets/"));
        assert!(!target.join("layout_editor_assets").exists());
        for (name, value) in files {
            assert_eq!(fs::read_to_string(target.join(name)).unwrap(), value);
        }
        assert!(target.join("assets/fonts/empty").is_dir());
        for (name, _) in files {
            fs::write(target.join(name), "custom").unwrap();
            fs::write(source.join(name), "new source").unwrap();
        }
        fs::remove_file(target.join("tables/fr/bosses.toml")).unwrap();
        fs::write(source.join("assets/icons/new.png"), "new").unwrap();
        // Existing override files remain untouched; staging must not delete user data.
        fs::write(target.join(EMBEDDED_GOODS), "custom external override").unwrap();
        stage(&source, &target).unwrap();
        for (name, _) in files {
            assert_eq!(fs::read_to_string(target.join(name)).unwrap(),
                if name == "tables/fr/bosses.toml" { "new source" } else { "custom" });
        }
        assert_eq!(fs::read_to_string(target.join("assets/icons/new.png")).unwrap(), "new");
        assert_eq!(fs::read_to_string(target.join(EMBEDDED_GOODS)).unwrap(), "custom external override");
        assert!(!target.join("plugins").exists());
    }
}
