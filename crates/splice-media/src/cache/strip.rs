//! `.splicestrip`: a filmstrip as raw tiles, read straight into memory.
//!
//! ```text
//! magic  "SPLSTRIP"            8 bytes
//! version u32 = 1              little-endian, like every number here
//! width, height, count  u32
//! interval  f64                seconds between tiles
//! tiles  count × width × height × 4 bytes   RGBA, straight alpha
//! ```

use crate::{Filmstrip, VideoFrame};
use std::io::{BufWriter, Error, ErrorKind, Write};
use std::path::Path;
use std::sync::Arc;

pub const EXTENSION: &str = "splicestrip";
const MAGIC: &[u8; 8] = b"SPLSTRIP";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 * 4 + 8;

pub fn write(path: &Path, s: &Filmstrip) -> std::io::Result<()> {
    let (w, h) = s.frames.first().map_or((0, 0), |f| (f.width, f.height));
    if s.frames.iter().any(|f| (f.width, f.height) != (w, h) || f.rgba.len() != (w * h * 4) as usize) {
        return Err(Error::new(ErrorKind::InvalidInput, "tiles differ in size"));
    }
    let tmp = path.with_extension("tmp");
    let mut out = BufWriter::new(std::fs::File::create(&tmp)?);
    out.write_all(MAGIC)?;
    for n in [VERSION, w, h, s.frames.len() as u32] {
        out.write_all(&n.to_le_bytes())?;
    }
    out.write_all(&s.interval.to_le_bytes())?;
    for f in &s.frames {
        out.write_all(&f.rgba)?;
    }
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    std::fs::rename(tmp, path)
}

pub fn read(path: &Path) -> std::io::Result<Filmstrip> {
    let bytes = std::fs::read(path)?;
    let bad = || Error::new(ErrorKind::InvalidData, "not a Splice filmstrip");
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return Err(bad());
    }
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let (version, w, h, count) = (u32_at(8), u32_at(12), u32_at(16), u32_at(20) as usize);
    let interval = f64::from_le_bytes(bytes[24..32].try_into().unwrap());
    let tile = (w as usize) * (h as usize) * 4;
    if version != VERSION || bytes.len() != HEADER + tile * count {
        return Err(bad());
    }
    let frames = bytes[HEADER..].chunks_exact(tile.max(1)).take(count).map(|t| VideoFrame { width: w, height: h, rgba: Arc::new(t.to_vec()) }).collect();
    Ok(Filmstrip { interval, frames })
}

/// One tile as a PNG file.
pub fn write_png(path: &Path, f: &VideoFrame) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    let tmp = path.with_extension("tmp");
    let mut enc = png::Encoder::new(BufWriter::new(std::fs::File::create(&tmp)?), f.width, f.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(Error::other)?;
    w.write_image_data(&f.rgba).map_err(Error::other)?;
    w.finish().map_err(Error::other)?;
    std::fs::rename(tmp, path)
}
