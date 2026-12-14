//! Windows: .lnk shortcuts (via WScript.Shell), `.splice` association and
//! the "Apps & features" uninstall entry, all per-user (HKCU).

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

const NO_WINDOW: u32 = 0x0800_0000;
pub const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Splice";

pub fn reg(args: &[&str]) -> bool {
    Command::new("reg").args(args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success())
}

fn shortcut(lnk: &Path, exe: &Path) -> bool {
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='Splice video editor';$s.Save()",
        lnk.display(),
        exe.display(),
        exe.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        exe.display()
    );
    Command::new("powershell").args(["-NoProfile", "-Command", &ps]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success())
}

pub fn integrate(_dir: &Path, exe: &Path, desktop: bool, menu: bool, assoc: bool, log: &mut dyn FnMut(String), extras: &mut Vec<String>) {
    let mut make = |lnk: std::path::PathBuf, what: &str| {
        if let Some(p) = lnk.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if shortcut(&lnk, exe) {
            extras.push(format!("file:{}", lnk.display()));
            log(format!("Created {what}"));
        }
    };
    if desktop {
        if let Some(d) = dirs::desktop_dir() {
            make(d.join("Splice.lnk"), "desktop shortcut");
        }
    }
    if menu {
        let programs = dirs::data_dir().unwrap_or_default().join(r"Microsoft\Windows\Start Menu\Programs");
        make(programs.join("Splice.lnk"), "Start menu entry");
    }
    if assoc {
        let cmd = format!("\"{}\" \"%1\"", exe.display());
        let icon = format!("{},0", exe.display());
        let ok = reg(&["add", r"HKCU\Software\Classes\.splice", "/ve", "/d", "Splice.Project", "/f"])
            && reg(&["add", r"HKCU\Software\Classes\.spliceproj2", "/ve", "/d", "Splice.Project", "/f"])
            && reg(&["add", r"HKCU\Software\Classes\Splice.Project", "/ve", "/d", "Splice Project", "/f"])
            && reg(&["add", r"HKCU\Software\Classes\Splice.Project\DefaultIcon", "/ve", "/d", &icon, "/f"])
            && reg(&["add", r"HKCU\Software\Classes\Splice.Project\shell\open\command", "/ve", "/d", &cmd, "/f"]);
        if ok {
            extras.push(r"reg:HKCU\Software\Classes\.splice".into());
            extras.push(r"reg:HKCU\Software\Classes\.spliceproj2".into());
            extras.push(r"reg:HKCU\Software\Classes\Splice.Project".into());
            log("Associated .splice and .spliceproj2 project files".into());
        }
    }
}
