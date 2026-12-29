mod inject;
mod process;


use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::Parser;
use tracing::{error, info};

use crate::inject::inject_loadlibrary;
use crate::process::{find_process_by_name, is_process_x64, list_loaded_modules};


const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const TARGET_PROCESS: &str = "DarkSoulsIII.exe";
const EAC_MODULE_HINTS: &[&str] = &[
    "EasyAntiCheat_EOS.dll",
    "EasyAntiCheat.dll",
    "start_protected_game.exe",
];

#[derive(Parser, Debug)]
#[command(name = "ds3_overlay_injector")]
#[command(
    about = "Inject ds3_overlay.dll into a running DarkSoulsIII.exe (offline, read-only overlay)"
)]
struct Args {
    /// Path to ds3_overlay.dll (default: next to this executable)
    #[arg(long)]
    dll: Option<PathBuf>,

    /// Validate only; do not inject
    #[arg(long)]
    dry_run: bool,

}

fn main() -> Result<()> {
    let _guard = ds3_overlay_common::init_file_logging("injector", "ds3_injector.log", None)
        .context("Failed to initialize logging")?;

    let args = Args::parse();
    info!("ds3_overlay_injector v{CURRENT_VERSION} starting");

    let proc = find_process_by_name(TARGET_PROCESS)?.context("DarkSoulsIII.exe is not running")?;

    if !is_process_x64(proc.pid)? {
        error!("Target process is not x64");
        bail!("Target process architecture must be x64");
    }
    info!("Architecture validation: x64 OK");

    let dll_path = resolve_dll_path(args.dll)?.canonicalize()?;
    info!("DLL path: {}", dll_path.display());

    if !dll_path.exists() {
        error!("DLL not found at {}", dll_path.display());
        bail!("DLL file does not exist");
    }
    if dll_path.extension().and_then(|e| e.to_str()) != Some("dll") {
        bail!("Expected a .dll file");
    }
    info!("DLL path validation OK");

    let modules = list_loaded_modules(proc.pid)?;
    if modules.iter().any(|m| EAC_MODULE_HINTS.iter().any(|h| m.eq_ignore_ascii_case(h))) { bail!("Protected process detected; injection refused"); }
    if modules.iter().any(|m| m.eq_ignore_ascii_case("ds3_overlay.dll")) { bail!("Overlay already loaded"); }

    if args.dry_run {
        info!("Dry-run complete — injection skipped");
        return Ok(());
    }

    info!("Starting injection (LoadLibraryW via CreateRemoteThread)...");
    match inject_loadlibrary(proc.pid, &dll_path) {
        Ok(()) => {
            info!("Injection succeeded");
            Ok(())
        }
        Err(e) => {
            error!("Injection failed: {e:?}");
            Err(e)
        }
    }
}

fn resolve_dll_path(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p);
    }
    let exe_dir = std::env::current_exe()
        .context("current_exe")?
        .parent()
        .map(|p| p.to_path_buf())
        .context("exe has no parent")?;
    Ok(exe_dir.join("ds3_overlay.dll"))
}

