//! Desktop integration: shortcuts, app-menu entry, `.splice` association.
//! Returns "extras" (created files / registry keys) for the uninstaller.

use std::path::Path;

#[cfg(unix)]
pub fn set_exec(path: &Path, exec: bool) {
    use std::os::unix::fs::PermissionsExt;
    if exec {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(not(unix))]
pub fn set_exec(_: &Path, _: bool) {}

pub fn integrate(dir: &Path, exe: &Path, flags: (bool, bool, bool), log: &mut dyn FnMut(String)) -> Vec<String> {
    let (desktop, menu, assoc) = flags;
    let mut extras = Vec::new();
    #[cfg(windows)]
    windows::integrate(dir, exe, desktop, menu, assoc, log, &mut extras);
    #[cfg(all(unix, not(target_os = "macos")))]
    linux::integrate(dir, exe, desktop, menu, assoc, log, &mut extras);
    #[cfg(target_os = "macos")]
    {
        let _ = (dir, exe, desktop, menu, assoc);
        log("Shortcuts are not created on macOS – drag Splice to the Dock".into());
    }
    extras
}

#[cfg(all(unix, not(target_os = "macos")))]
#[path = "shell_linux.rs"]
mod linux;
#[cfg(windows)]
#[path = "shell_windows.rs"]
pub mod windows;
