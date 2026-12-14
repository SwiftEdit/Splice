//! Background installation: copies the chosen payload files, then sets up
//! shortcuts, file association and the uninstaller.

use crate::components::{Choices, EXE};
use crate::payload::Payload;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
pub struct Status {
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub current: String,
    pub log: Vec<String>,
    pub finished: bool,
    pub error: Option<String>,
}

pub type Shared = Arc<Mutex<Status>>;

/// `old_files`: files of the installation being updated; those the new
/// version no longer has are removed afterwards.
pub fn start(payload: Arc<Payload>, dir: PathBuf, choices: &Choices, old_files: Vec<String>) -> Shared {
    let status: Shared = Arc::new(Mutex::new(Status { total_bytes: choices.total(&payload), ..Default::default() }));
    let flags = (choices.desktop_shortcut, choices.menu_entry, choices.associate);
    let wanted: Vec<_> = payload.entries.iter().filter(|e| choices.wants(e)).cloned().collect();
    let st = status.clone();
    std::thread::spawn(move || {
        let result = if crate::existing::is_running(&dir) { Err(in_use()) } else { run(&payload, &wanted, &dir, flags, &old_files, &st) };
        let mut s = st.lock().unwrap();
        if let Err(e) = result {
            s.error = Some(describe(&e, &dir));
        }
        s.finished = true;
    });
    status
}

fn in_use() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::ResourceBusy, "Splice is running")
}

/// Error text for the user; "file in use" means Splice is still open.
fn describe(e: &std::io::Error, dir: &Path) -> String {
    let busy = e.kind() == std::io::ErrorKind::ResourceBusy
        || matches!(e.raw_os_error(), Some(32) | Some(33)) // Windows: sharing / lock violation
        || (cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && crate::existing::is_running(dir));
    if busy {
        "Splice is still running, so its files could not be replaced. Close Splice completely, then click Retry.".into()
    } else {
        format!("Could not copy the files: {e}")
    }
}

fn run(p: &Payload, wanted: &[crate::payload::Entry], dir: &Path, flags: (bool, bool, bool), old_files: &[String], st: &Shared) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut installed = Vec::new();
    for e in wanted {
        st.lock().unwrap().current = e.rel.clone();
        let target = dir.join(&e.rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&target)?;
        let mut src = p.open(e)?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = std::io::Read::read(&mut src, &mut buf)?;
            if n == 0 {
                break;
            }
            std::io::Write::write_all(&mut out, &buf[..n])?;
            st.lock().unwrap().done_bytes += n as u64;
        }
        crate::shell::set_exec(&target, e.exec || e.rel == EXE);
        installed.push(e.rel.clone());
    }
    log(st, format!("Copied {} files", installed.len()));
    // Update: remove files of the old version that the new one no longer has.
    let own = [crate::uninstall::UNINSTALLER, "uninstall.ron", "uninstall.json", "uninstall.json.bak"];
    let stale: Vec<_> = old_files.iter().filter(|f| !installed.contains(f) && !own.contains(&f.as_str()) && !f.contains("..")).collect();
    for f in &stale {
        let _ = std::fs::remove_file(dir.join(f));
    }
    if !stale.is_empty() {
        log(st, format!("Removed {} old files", stale.len()));
    }
    let exe = dir.join(EXE);
    let mut extras = crate::shell::integrate(dir, &exe, flags, &mut |m| log(st, m));
    extras.extend(crate::uninstall::write(dir, &installed)?);
    crate::uninstall::save_manifest(dir, &installed, &extras)?;
    log(st, "Registered uninstaller".into());
    Ok(())
}

fn log(st: &Shared, msg: String) {
    st.lock().unwrap().log.push(msg);
}
