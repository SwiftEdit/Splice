//! Recursive file listing for folder payloads (also used by the packer).

use crate::payload::Entry;
use std::path::Path;

pub fn files(root: &Path) -> Option<Vec<Entry>> {
    if !root.is_dir() {
        return None;
    }
    let mut out = Vec::new();
    visit(root, root, &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Some(out)
}

fn visit(root: &Path, dir: &Path, out: &mut Vec<Entry>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for item in read.flatten() {
        let path = item.path();
        let Ok(meta) = item.metadata() else { continue };
        if meta.is_dir() {
            visit(root, &path, out);
            continue;
        }
        let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        out.push(Entry { rel, size: meta.len(), offset: 0, exec: is_exec(&meta) });
    }
}

#[cfg(unix)]
fn is_exec(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_exec(_: &std::fs::Metadata) -> bool {
    false
}
