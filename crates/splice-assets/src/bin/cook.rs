//! Cooks `assets/fonts` and `assets/brand/*.svg` into `base.d89pak`
//! (single layout, zstd). Usage: `splice-cook [output]` (default
//! `target/base.d89pak`).

use d89_formats::pak::{PakSource, PakWriteOptions, PakWriter};
use std::path::{Path, PathBuf};

fn add_dir(w: &mut PakWriter, root: &Path, rel: &str, keep: fn(&str) -> bool) {
    let mut names: Vec<_> = std::fs::read_dir(root.join(rel)).expect("assets folder").flatten().collect();
    names.sort_by_key(|e| e.file_name());
    for e in names {
        let name = e.file_name().to_string_lossy().into_owned();
        if e.path().is_file() && keep(&name) {
            w.add(&format!("{rel}/{name}"), PakSource::Path(e.path()));
        }
    }
}

fn main() {
    let out = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("target").join(splice_assets::PAK_NAME));
    let root = splice_assets::source_dir();
    let mut w = PakWriter::new(PakWriteOptions { split: false, zstd_level: 19, ..Default::default() });
    add_dir(&mut w, &root, "fonts", |n| n.ends_with(".ttf"));
    add_dir(&mut w, &root, "brand", |n| n.ends_with(".svg"));
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("output folder");
    }
    let s = w.finish(&out).expect("write pak");
    println!("{}: {} files, {} -> {} bytes", out.display(), s.files, s.raw_bytes, s.packed_bytes);
}
