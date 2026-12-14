//! `.peaks`: waveform peaks, one byte per bucket and channel.
//!
//! ```text
//! magic  "SPLPEAKS"            8 bytes
//! version u32 = 1              little-endian
//! bucket  u32                  samples per bucket
//! channels u32, buckets u32
//! peaks  channels × buckets bytes   0–255 = peak 0.0–1.0, channel after channel
//! ```

use crate::Waveform;
use std::io::{Error, ErrorKind};
use std::path::Path;

pub const EXTENSION: &str = "peaks";
const MAGIC: &[u8; 8] = b"SPLPEAKS";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 * 4;

pub fn write(path: &Path, w: &Waveform) -> std::io::Result<()> {
    let buckets = w.channels.first().map_or(0, Vec::len);
    let mut out = Vec::with_capacity(HEADER + buckets * w.channels.len());
    out.extend_from_slice(MAGIC);
    for n in [VERSION, w.bucket as u32, w.channels.len() as u32, buckets as u32] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    for ch in &w.channels {
        // Round up so a quiet peak never disappears.
        out.extend((0..buckets).map(|i| (ch.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).ceil() as u8));
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(tmp, path)
}

pub fn read(path: &Path) -> std::io::Result<Waveform> {
    let b = std::fs::read(path)?;
    let bad = || Error::new(ErrorKind::InvalidData, "not a Splice peak file");
    if b.len() < HEADER || &b[..8] != MAGIC {
        return Err(bad());
    }
    let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    let (version, bucket, channels, buckets) = (u(8), u(12), u(16), u(20));
    if version != VERSION as usize || bucket == 0 || b.len() != HEADER + channels * buckets {
        return Err(bad());
    }
    let channels = (0..channels).map(|c| b[HEADER + c * buckets..HEADER + (c + 1) * buckets].iter().map(|&v| v as f32 / 255.0).collect()).collect();
    Ok(Waveform { bucket, channels })
}
