//! Finds an existing Splice installation (to update it in place) and checks
//! whether Splice is running (its files cannot be replaced then).

use crate::components::{default_dir, Choices, EXE};
use crate::uninstall::Manifest;
use std::path::{Path, PathBuf};

pub struct Existing {
    pub dir: PathBuf,
    pub version: String,
    pub manifest: Manifest,
}

impl Existing {
    /// The options chosen at the first install, read back from what it created.
    pub fn choices(&self) -> Choices {
        let x = &self.manifest.extras;
        let has = |needle: &str| x.iter().any(|e| e.to_lowercase().replace('\\', "/").contains(needle));
        let desktop = dirs::desktop_dir().map(|d| d.display().to_string().to_lowercase().replace('\\', "/"));
        Choices {
            ffmpeg: self.manifest.files.iter().any(|f| f.starts_with("bin/")),
            desktop_shortcut: desktop.is_some_and(|d| has(&format!("file:{d}/"))),
            menu_entry: has("start menu/") || has("applications/splice.desktop"),
            associate: has("classes/.splice") || has("mime/packages/splice.xml"),
            launch_after: true,
        }
    }
}

/// Install folder of an earlier install: from the uninstall entry (Windows),
/// else the default folder.
pub fn find(override_dir: Option<&Path>) -> Option<Existing> {
    let mut candidates = Vec::new();
    if let Some(d) = override_dir {
        candidates.push(d.to_path_buf());
    }
    #[cfg(windows)]
    if let Some(d) = registry_location() {
        candidates.push(d);
    }
    candidates.push(default_dir());
    candidates.into_iter().find_map(|dir| {
        let manifest = Manifest::load(&dir)?;
        let version = if manifest.version.is_empty() { "earlier build".to_string() } else { manifest.version.clone() };
        Some(Existing { dir, version, manifest })
    })
}

#[cfg(windows)]
fn registry_location() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(["query", crate::shell::windows::UNINSTALL_KEY, "/v", "InstallLocation"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("InstallLocation"))?;
    let value = line.split("REG_SZ").nth(1)?.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

/// True while the installed Splice in `dir` is running.
pub fn is_running(dir: &Path) -> bool {
    running_impl(dir)
}

#[cfg(windows)]
fn running_impl(dir: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    // A running .exe cannot be opened for writing (sharing violation).
    let exe = dir.join(EXE);
    if exe.exists() && std::fs::OpenOptions::new().write(true).open(&exe).is_err() {
        return true;
    }
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {EXE}"), "/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000)
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(EXE))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn running_impl(dir: &Path) -> bool {
    let exe = dir.join(EXE);
    let Ok(procs) = std::fs::read_dir("/proc") else { return false };
    procs.flatten().any(|p| {
        std::fs::read_link(p.path().join("exe")).is_ok_and(|target| {
            let t = target.to_string_lossy();
            Path::new(t.trim_end_matches(" (deleted)")) == exe
        })
    })
}

#[cfg(target_os = "macos")]
fn running_impl(_dir: &Path) -> bool {
    false
}
