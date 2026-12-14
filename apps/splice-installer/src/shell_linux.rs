//! Linux: freedesktop `.desktop` entry, desktop shortcut and MIME type.

use std::path::Path;

pub fn integrate(dir: &Path, exe: &Path, desktop: bool, menu: bool, assoc: bool, log: &mut dyn FnMut(String), extras: &mut Vec<String>) {
    let data = dirs::data_dir().unwrap_or_default();
    let icon = dir.join("splice.png");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Splice\nGenericName=Video Editor\nComment=Professional video editor by SwiftEdit\n\
         Exec=\"{}\" %f\nIcon={}\nTerminal=false\nCategories=AudioVideo;Video;AudioVideoEditing;\n{}",
        exe.display(),
        icon.display(),
        if assoc { "MimeType=application/x-splice-project;\n" } else { "" }
    );
    let mut write = |path: std::path::PathBuf, what: &str| {
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if std::fs::write(&path, &entry).is_ok() {
            super::set_exec(&path, true);
            extras.push(format!("file:{}", path.display()));
            log(format!("Created {what}"));
        }
    };
    if menu {
        write(data.join("applications").join("splice.desktop"), "application menu entry");
    }
    if desktop {
        if let Some(d) = dirs::desktop_dir() {
            write(d.join("splice.desktop"), "desktop shortcut");
        }
    }
    if assoc {
        let xml = r#"<?xml version="1.0"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-splice-project"><comment>Splice project</comment><glob pattern="*.splice"/><glob pattern="*.spliceproj2"/></mime-type>
</mime-info>
"#;
        let path = data.join("mime").join("packages").join("splice.xml");
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&data));
        if std::fs::write(&path, xml).is_ok() {
            let _ = std::process::Command::new("update-mime-database").arg(data.join("mime")).status();
            extras.push(format!("file:{}", path.display()));
            log("Associated .splice and .spliceproj2 project files".into());
        }
    }
}
