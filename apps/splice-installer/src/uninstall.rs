//! Uninstaller: the setup copies itself into the install folder; started
//! with `--uninstall` it removes everything listed in `uninstall.json`.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const UNINSTALLER: &str = if cfg!(windows) { "Uninstall Splice.exe" } else { "uninstall-splice" };

#[derive(Serialize, Deserialize, Default)]
pub struct Manifest {
    pub files: Vec<String>,
    pub extras: Vec<String>,
    /// Version label of the installed build (missing in early installs).
    #[serde(default)]
    pub version: String,
}

impl Manifest {
    pub fn load(dir: &Path) -> Option<Manifest> {
        serde_json::from_str(&std::fs::read_to_string(dir.join("uninstall.json")).ok()?).ok()
    }
}

/// Copies the uninstaller and registers it; returns extra items to remove.
pub fn write(dir: &Path, _installed: &[String]) -> std::io::Result<Vec<String>> {
    let me = std::env::current_exe()?;
    let target = dir.join(UNINSTALLER);
    // Only the setup program itself is needed, not its appended payload.
    let size = crate::payload::Payload::locate().and_then(|p| p.entries.iter().map(|e| e.offset).filter(|o| *o > 0).min());
    let bytes = std::fs::read(&me)?;
    std::fs::write(&target, &bytes[..size.map(|s| s as usize).unwrap_or(bytes.len())])?;
    crate::shell::set_exec(&target, true);
    #[allow(unused_mut)]
    let mut extras = Vec::new();
    #[cfg(windows)]
    {
        use crate::shell::windows::{reg, UNINSTALL_KEY};
        let exe = dir.join(crate::components::EXE).display().to_string();
        let un = format!("\"{}\" --uninstall", target.display());
        let version = splice_ui::brand::version_label();
        let version = version.as_str();
        let loc = dir.display().to_string();
        for (k, v) in [("DisplayName", "Splice"), ("Publisher", "SwiftEdit"), ("DisplayVersion", version), ("DisplayIcon", exe.as_str()), ("UninstallString", un.as_str()), ("InstallLocation", loc.as_str())] {
            reg(&["add", UNINSTALL_KEY, "/v", k, "/d", v, "/f"]);
        }
        extras.push(format!("reg:{UNINSTALL_KEY}"));
    }
    Ok(extras)
}

pub fn save_manifest(dir: &Path, files: &[String], extras: &[String]) -> std::io::Result<()> {
    let mut files = files.to_vec();
    files.push(UNINSTALLER.into());
    files.push("uninstall.json".into());
    let m = Manifest { files, extras: extras.to_vec(), version: splice_ui::brand::version_label() };
    std::fs::write(dir.join("uninstall.json"), serde_json::to_vec_pretty(&m)?)
}

/// `--uninstall`: confirm, then remove files, shortcuts and registry keys.
pub fn run() {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else { return };
    let Ok(text) = std::fs::read_to_string(dir.join("uninstall.json")) else {
        rfd::MessageDialog::new().set_title("Splice").set_description("No Splice installation found here.").show();
        return;
    };
    let Ok(m) = serde_json::from_str::<Manifest>(&text) else { return };
    let ok = rfd::MessageDialog::new()
        .set_title("Uninstall Splice")
        .set_description("Remove Splice and all of its components from this computer?\nYour projects and media are not touched.")
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if ok != rfd::MessageDialogResult::Yes {
        return;
    }
    for f in m.files.iter().filter(|f| f.as_str() != UNINSTALLER) {
        let _ = std::fs::remove_file(dir.join(f));
    }
    for x in &m.extras {
        if let Some(p) = x.strip_prefix("file:") {
            let _ = std::fs::remove_file(p);
        }
        #[cfg(windows)]
        if let Some(k) = x.strip_prefix("reg:") {
            crate::shell::windows::reg(&["delete", k, "/f"]);
        }
    }
    remove_self(&dir);
    rfd::MessageDialog::new().set_title("Splice").set_description("Splice has been removed.").show();
}

#[cfg(windows)]
fn remove_self(dir: &Path) {
    // A running .exe cannot delete itself: let cmd finish the job.
    let script = format!("ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display());
    let _ = std::process::Command::new("cmd").args(["/C", &script]).spawn();
}

#[cfg(not(windows))]
fn remove_self(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}
