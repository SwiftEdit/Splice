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

pub fn start(payload: Arc<Payload>, dir: PathBuf, choices: &Choices) -> Shared {
    let status: Shared = Arc::new(Mutex::new(Status { total_bytes: choices.total(&payload), ..Default::default() }));
    let flags = (choices.desktop_shortcut, choices.menu_entry, choices.associate);
    let wanted: Vec<_> = payload.entries.iter().filter(|e| choices.wants(e)).cloned().collect();
    let st = status.clone();
    std::thread::spawn(move || {
        let result = run(&payload, &wanted, &dir, flags, &st);
        let mut s = st.lock().unwrap();
        if let Err(e) = result {
            s.error = Some(e.to_string());
        }
        s.finished = true;
    });
    status
}

fn run(p: &Payload, wanted: &[crate::payload::Entry], dir: &Path, flags: (bool, bool, bool), st: &Shared) -> std::io::Result<()> {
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
