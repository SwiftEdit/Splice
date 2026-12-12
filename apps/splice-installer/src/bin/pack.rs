//! Builds the single-file installer: appends a payload folder to the setup
//! executable. Usage: `splice-pack <splice-setup> <payload-dir> <output>`.

#[allow(dead_code)]
#[path = "../payload.rs"]
mod payload;
#[path = "../walk.rs"]
mod walk;

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("usage: splice-pack <splice-setup> <payload-dir> <output>");
        std::process::exit(2);
    }
    let (setup, dir, out) = (&args[1], std::path::Path::new(&args[2]), &args[3]);
    let mut entries = walk::files(dir).expect("payload dir");
    std::fs::copy(setup, out).expect("copy setup");
    let mut f = std::fs::OpenOptions::new().append(true).open(out).expect("open output");
    let mut offset = std::fs::metadata(out).expect("meta").len();
    for e in &mut entries {
        let bytes = std::fs::read(dir.join(&e.rel)).expect("read payload file");
        f.write_all(&bytes).expect("write");
        e.offset = offset;
        offset += bytes.len() as u64;
    }
    let index = serde_json::to_vec(&entries).expect("index");
    f.write_all(&index).expect("write index");
    f.write_all(&(index.len() as u64).to_le_bytes()).expect("write len");
    f.write_all(payload::MAGIC).expect("write magic");
    let total: u64 = entries.iter().map(|e| e.size).sum();
    println!("packed {} files ({:.1} MB) into {out}", entries.len(), total as f64 / 1_048_576.0);
}
