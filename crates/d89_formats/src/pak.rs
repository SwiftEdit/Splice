//! # `.d89pak` archive format (version 1)
//!
//! A pak is a **solid stream** of files (sorted by logical path) that is cut
//! into **content-defined chunks** (FastCDC, 2 MiB average, at most 4 MB).
//! Every chunk is compressed independently (zstd or stored) and identified by
//! its xxh3-128 content hash.
//!
//! Two layouts (header flag [`FLAG_SPLIT`]):
//! * **Split** (shipping default): the `.d89pak` holds only header + TOC; every
//!   unique chunk is its own file `chunks/<hash>-<z|s>.d89c` next to it. No file
//!   is larger than 4 MB, and a content change only adds/removes chunk files,
//!   so Steam's depot diff ships exactly the changed chunks and never has to
//!   rewrite a multi-GB file on the player's disk. Paks in one folder share
//!   the chunk store (identical chunks are stored once).
//! * **Single**: chunk data inline between header and TOC (tests, tools).
//!
//! Why this layout:
//! * **Delta updates.** Content-defined boundaries re-synchronise after an
//!   edit, so changing one texture only changes the chunks around it. A patcher
//!   compares chunk hashes of two TOCs and downloads only the missing chunks.
//! * **Deduplication.** Identical chunks are stored once (same hash ⇒ same bytes).
//! * **Streaming.** Any byte range of any file can be read by decompressing only
//!   the chunks that cover it (used by video streaming and world streaming).
//! * **Integrity.** Every chunk is verified against its hash when decoded.
//!
//! Single layout:
//! ```text
//! +---------------------------+ 0
//! | Header (64 bytes)         |
//! +---------------------------+ 64
//! | packed chunk data ...     |
//! +---------------------------+ toc_offset
//! | TOC (zstd)                |
//! |   string table            |
//! |   chunk records (48 B)    |
//! |   file records  (32 B)    |
//! +---------------------------+
//! ```

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use xxhash_rust::xxh3::{xxh3_64, xxh3_128};

use crate::bin::{BinReader, BinWriter};
use crate::{FormatError, Result, path};

pub const MAGIC: &[u8; 8] = b"D89PAK\0\x1A";
pub const VERSION: u32 = 1;
pub const HEADER_SIZE: u64 = 64;
pub const EXTENSION: &str = "d89pak";
/// Header flag: chunk data lives in [`CHUNK_DIR`] instead of inside the pak.
pub const FLAG_SPLIT: u32 = 1;
/// Chunk store folder (next to the `.d89pak`) for the split layout.
pub const CHUNK_DIR: &str = "chunks";
/// Largest chunk (and so largest chunk file) in bytes.
pub const MAX_CHUNK: u32 = 4_000_000;

/// File name of a chunk in the split layout. The codec is part of the name,
/// so paks cooked with different settings can share one store safely.
pub fn chunk_file_name(hash: u128, codec: Codec) -> String {
    let c = match codec {
        Codec::Stored => 's',
        Codec::Zstd => 'z',
    };
    format!("{hash:032x}-{c}.d89c")
}

const CHUNK_RECORD_SIZE: usize = 48;
const FILE_RECORD_SIZE: usize = 32;

/// How a chunk's bytes are stored on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Codec {
    Stored = 0,
    Zstd = 1,
}

impl Codec {
    fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Stored),
            1 => Ok(Self::Zstd),
            _ => Err(FormatError::corrupt("pak chunk", format!("unknown codec {v}"))),
        }
    }
}

/// Content-defined chunking parameters.
///
/// Defaults: min 512 KiB, average 2 MiB, max 4 MB (2026-11-12: no shipped
/// file above 4 MB for Steam updates, see `docs/tech/asset-pipeline.md`).
#[derive(Clone, Copy, Debug)]
pub struct ChunkingParams {
    pub min_size: u32,
    pub avg_size: u32,
    pub max_size: u32,
}

impl Default for ChunkingParams {
    fn default() -> Self {
        Self { min_size: 512 << 10, avg_size: 2 << 20, max_size: MAX_CHUNK }
    }
}

/// One chunk of the solid stream.
#[derive(Clone, Copy, Debug)]
pub struct ChunkRecord {
    /// Offset of this chunk inside the logical (uncompressed) stream.
    pub stream_offset: u64,
    pub raw_size: u32,
    pub packed_size: u32,
    /// Absolute offset of the packed bytes inside the pak file.
    pub packed_offset: u64,
    /// xxh3-128 of the raw (uncompressed) chunk bytes. Identity for delta patching.
    pub hash: u128,
    pub codec: Codec,
}

/// One file inside the solid stream.
#[derive(Clone, Debug)]
pub struct FileRecord {
    pub path: String,
    pub stream_offset: u64,
    pub size: u64,
    pub path_hash: u64,
}

#[derive(Clone, Copy, Debug)]
struct Header {
    flags: u32,
    toc_offset: u64,
    toc_packed_size: u64,
    toc_raw_size: u64,
    toc_hash: u64,
    chunk_count: u32,
    file_count: u32,
}

impl Header {
    fn write(&self) -> Vec<u8> {
        let mut w = BinWriter::with_capacity(HEADER_SIZE as usize);
        w.bytes(MAGIC)
            .u32(VERSION)
            .u32(self.flags)
            .u64(self.toc_offset)
            .u64(self.toc_packed_size)
            .u64(self.toc_raw_size)
            .u64(self.toc_hash)
            .u32(self.chunk_count)
            .u32(self.file_count);
        w.pad(HEADER_SIZE as usize - w.len());
        w.into_inner()
    }

    fn read(data: &[u8]) -> Result<Self> {
        let mut r = BinReader::new(data, "pak header");
        r.magic(MAGIC)?;
        r.version(VERSION)?;
        Ok(Self {
            flags: r.u32()?,
            toc_offset: r.u64()?,
            toc_packed_size: r.u64()?,
            toc_raw_size: r.u64()?,
            toc_hash: r.u64()?,
            chunk_count: r.u32()?,
            file_count: r.u32()?,
        })
    }
}

// ---------------------------------------------------------------------------
// Writer
// ---------------------------------------------------------------------------

/// Where the bytes of a file come from when packing.
pub enum PakSource {
    Path(PathBuf),
    Bytes(Arc<Vec<u8>>),
}

impl PakSource {
    fn len(&self) -> io::Result<u64> {
        match self {
            PakSource::Path(p) => Ok(std::fs::metadata(p)?.len()),
            PakSource::Bytes(b) => Ok(b.len() as u64),
        }
    }
    fn open(&self) -> io::Result<Box<dyn Read + Send>> {
        match self {
            PakSource::Path(p) => Ok(Box::new(io::BufReader::new(File::open(p)?))),
            PakSource::Bytes(b) => Ok(Box::new(io::Cursor::new(SharedBytes(b.clone())))),
        }
    }
}

struct SharedBytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Options for [`PakWriter`].
#[derive(Clone, Debug)]
pub struct PakWriteOptions {
    pub chunking: ChunkingParams,
    /// zstd level (1..=22). 6 is a good speed/size balance for 30+ GB builds.
    pub zstd_level: i32,
    /// Chunks that do not shrink below this ratio are stored uncompressed
    /// (already-compressed data such as Ogg/Opus).
    pub store_threshold: f32,
    /// Split layout: chunks as separate files in `<pak dir>/chunks/`.
    pub split: bool,
}

impl Default for PakWriteOptions {
    fn default() -> Self {
        Self { chunking: ChunkingParams::default(), zstd_level: 6, store_threshold: 0.97, split: true }
    }
}

/// Statistics returned by [`PakWriter::finish`].
#[derive(Clone, Debug, Default)]
pub struct PakStats {
    pub files: usize,
    pub chunks: usize,
    pub unique_chunks: usize,
    pub raw_bytes: u64,
    pub packed_bytes: u64,
}

/// Builds a `.d89pak` from a set of files.
pub struct PakWriter {
    entries: Vec<(String, PakSource)>,
    opts: PakWriteOptions,
}

impl PakWriter {
    pub fn new(opts: PakWriteOptions) -> Self {
        Self { entries: Vec::new(), opts }
    }

    /// Adds a file under `logical_path` (normalised automatically).
    pub fn add(&mut self, logical_path: &str, source: PakSource) {
        self.entries.push((path::normalize(logical_path), source));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Writes the archive to `out`.
    pub fn finish(self, out: &Path) -> Result<PakStats> {
        self.finish_with_progress(out, |_, _| {})
    }

    /// Like [`finish`](Self::finish), calling `progress(bytes_done, bytes_total)`
    /// after every chunk (raw stream bytes), for tools that show progress.
    pub fn finish_with_progress(mut self, out: &Path, mut progress: impl FnMut(u64, u64)) -> Result<PakStats> {
        // Deterministic order => stable chunk boundaries across builds.
        self.entries.sort_by(|a, b| a.0.cmp(&b.0));
        for w in self.entries.windows(2) {
            if w[0].0 == w[1].0 {
                return Err(FormatError::corrupt("pak writer", format!("duplicate path {}", w[0].0)));
            }
        }

        let mut files = Vec::with_capacity(self.entries.len());
        let mut offset = 0u64;
        for (p, src) in &self.entries {
            let size = src.len()?;
            files.push(FileRecord { path: p.clone(), stream_offset: offset, size, path_hash: xxh3_64(p.as_bytes()) });
            offset += size;
        }
        let stream_len = offset;

        let mut out_file = BufWriter::new(File::create(out)?);
        out_file.write_all(&[0u8; HEADER_SIZE as usize])?; // placeholder header
        let chunk_dir = out.parent().unwrap_or(Path::new(".")).join(CHUNK_DIR);
        if self.opts.split {
            std::fs::create_dir_all(&chunk_dir)?;
        }

        let sources: Vec<&PakSource> = self.entries.iter().map(|(_, s)| s).collect();
        let stream = ConcatReader::new(sources);
        let c = self.opts.chunking;
        let cdc = fastcdc::v2020::StreamCDC::new(stream, c.min_size as usize, c.avg_size as usize, c.max_size as usize);

        let mut chunks = Vec::new();
        let mut seen: HashMap<u128, (u64, u32, Codec)> = HashMap::new();
        let mut packed_pos = HEADER_SIZE;
        let mut stats = PakStats { files: files.len(), raw_bytes: stream_len, ..Default::default() };

        for item in cdc {
            let chunk = item.map_err(|e| FormatError::Io(io::Error::other(e.to_string())))?;
            let raw = chunk.data;
            let hash = xxh3_128(&raw);
            let (packed_offset, packed_size, codec) = if let Some(&existing) = seen.get(&hash) {
                existing
            } else {
                let compressed = zstd::bulk::compress(&raw, self.opts.zstd_level)?;
                let (bytes, codec) = if (compressed.len() as f32) < raw.len() as f32 * self.opts.store_threshold {
                    (compressed.as_slice(), Codec::Zstd)
                } else {
                    (raw.as_slice(), Codec::Stored)
                };
                stats.packed_bytes += bytes.len() as u64;
                let rec = if self.opts.split {
                    let file = chunk_dir.join(chunk_file_name(hash, codec));
                    if !file.is_file() {
                        std::fs::write(&file, bytes)?;
                    }
                    (0, bytes.len() as u32, codec)
                } else {
                    out_file.write_all(bytes)?;
                    let rec = (packed_pos, bytes.len() as u32, codec);
                    packed_pos += bytes.len() as u64;
                    rec
                };
                stats.unique_chunks += 1;
                seen.insert(hash, rec);
                rec
            };
            progress(chunk.offset + raw.len() as u64, stream_len);
            chunks.push(ChunkRecord {
                stream_offset: chunk.offset,
                raw_size: raw.len() as u32,
                packed_size,
                packed_offset,
                hash,
                codec,
            });
        }
        stats.chunks = chunks.len();

        // --- TOC ------------------------------------------------------------
        let mut strings = BinWriter::new();
        let mut file_recs = BinWriter::with_capacity(files.len() * FILE_RECORD_SIZE);
        for f in &files {
            let off = strings.len() as u32;
            strings.bytes(f.path.as_bytes());
            file_recs
                .u32(off)
                .u32(f.path.len() as u32)
                .u64(f.stream_offset)
                .u64(f.size)
                .u64(f.path_hash);
        }
        let mut toc = BinWriter::new();
        toc.u32(strings.len() as u32).bytes(&strings.buf);
        for c in &chunks {
            toc.u64(c.stream_offset)
                .u32(c.raw_size)
                .u32(c.packed_size)
                .u64(c.packed_offset)
                .u64(c.hash as u64)
                .u64((c.hash >> 64) as u64)
                .u8(c.codec as u8)
                .pad(7);
        }
        toc.bytes(&file_recs.buf);
        let toc_raw = toc.into_inner();
        let toc_packed = zstd::bulk::compress(&toc_raw, 19)?;
        out_file.write_all(&toc_packed)?;

        let header = Header {
            flags: if self.opts.split { FLAG_SPLIT } else { 0 },
            toc_offset: packed_pos,
            toc_packed_size: toc_packed.len() as u64,
            toc_raw_size: toc_raw.len() as u64,
            toc_hash: xxh3_64(&toc_packed),
            chunk_count: chunks.len() as u32,
            file_count: files.len() as u32,
        };
        let mut inner = out_file.into_inner().map_err(|e| e.into_error())?;
        inner.seek(SeekFrom::Start(0))?;
        inner.write_all(&header.write())?;
        inner.sync_all()?;

        stats.packed_bytes += HEADER_SIZE + toc_packed.len() as u64;
        Ok(stats)
    }
}

/// Reads several sources back to back as one stream.
struct ConcatReader<'a> {
    sources: Vec<&'a PakSource>,
    index: usize,
    current: Option<Box<dyn Read + Send>>,
}

impl<'a> ConcatReader<'a> {
    fn new(sources: Vec<&'a PakSource>) -> Self {
        Self { sources, index: 0, current: None }
    }
}

impl Read for ConcatReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.current.is_none() {
                let Some(src) = self.sources.get(self.index) else { return Ok(0) };
                self.current = Some(src.open()?);
            }
            let n = self.current.as_mut().unwrap().read(buf)?;
            if n > 0 {
                return Ok(n);
            }
            self.current = None;
            self.index += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Reader
// ---------------------------------------------------------------------------

/// Decompressed chunks kept around for sequential reads (tiny LRU).
struct ChunkCache {
    entries: Vec<(u32, Arc<Vec<u8>>)>,
    capacity: usize,
}

impl ChunkCache {
    fn get(&mut self, idx: u32) -> Option<Arc<Vec<u8>>> {
        let pos = self.entries.iter().position(|(i, _)| *i == idx)?;
        let e = self.entries.remove(pos);
        let data = e.1.clone();
        self.entries.push(e);
        Some(data)
    }
    fn put(&mut self, idx: u32, data: Arc<Vec<u8>>) {
        if self.entries.len() >= self.capacity {
            self.entries.remove(0);
        }
        self.entries.push((idx, data));
    }
}

/// Where a single-layout pak's bytes are read from.
enum Backing {
    File(File),
    /// The whole pak in memory (e.g. embedded in an executable).
    Memory(Arc<[u8]>),
}

impl Backing {
    fn read_exact_at(&self, buf: &mut [u8], offset: u64) -> io::Result<()> {
        match self {
            Backing::File(f) => read_exact_at(f, buf, offset),
            Backing::Memory(m) => {
                let src = usize::try_from(offset)
                    .ok()
                    .and_then(|o| m.get(o..o.checked_add(buf.len())?))
                    .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "short read"))?;
                buf.copy_from_slice(src);
                Ok(())
            }
        }
    }
}

/// A mounted, read-only `.d89pak`.
pub struct PakReader {
    path: PathBuf,
    file: Backing,
    chunks: Vec<ChunkRecord>,
    files: Vec<FileRecord>,
    index: HashMap<String, usize>,
    cache: Mutex<ChunkCache>,
    /// Split layout: folder holding the chunk files.
    chunk_dir: Option<PathBuf>,
}

impl PakReader {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let file = Backing::File(File::open(&path)?);
        Self::mount(path, file)
    }

    /// Mounts a single-layout pak held in memory. `name` is only used in
    /// error messages. Split paks need their chunk folder: use [`Self::open`].
    pub fn from_bytes(name: impl Into<PathBuf>, data: impl Into<Arc<[u8]>>) -> Result<Self> {
        let r = Self::mount(name.into(), Backing::Memory(data.into()))?;
        if r.chunk_dir.is_some() {
            return Err(FormatError::corrupt("pak header", "split pak cannot be read from memory"));
        }
        Ok(r)
    }

    fn mount(path: PathBuf, file: Backing) -> Result<Self> {
        let mut head = [0u8; HEADER_SIZE as usize];
        file.read_exact_at(&mut head, 0)?;
        let header = Header::read(&head)?;

        let mut toc_packed = vec![0u8; header.toc_packed_size as usize];
        file.read_exact_at(&mut toc_packed, header.toc_offset)?;
        if xxh3_64(&toc_packed) != header.toc_hash {
            return Err(FormatError::corrupt("pak toc", "hash mismatch"));
        }
        let toc = zstd::bulk::decompress(&toc_packed, header.toc_raw_size as usize)?;
        let mut r = BinReader::new(&toc, "pak toc");
        let str_len = r.u32()? as usize;
        let strings = r.take(str_len)?;

        let mut chunks = Vec::with_capacity(header.chunk_count as usize);
        for _ in 0..header.chunk_count {
            let stream_offset = r.u64()?;
            let raw_size = r.u32()?;
            let packed_size = r.u32()?;
            let packed_offset = r.u64()?;
            let lo = r.u64()? as u128;
            let hi = r.u64()? as u128;
            let codec = Codec::from_u8(r.u8()?)?;
            r.skip(7)?;
            chunks.push(ChunkRecord { stream_offset, raw_size, packed_size, packed_offset, hash: lo | (hi << 64), codec });
        }
        let _ = CHUNK_RECORD_SIZE;

        let mut files = Vec::with_capacity(header.file_count as usize);
        let mut index = HashMap::with_capacity(header.file_count as usize);
        for i in 0..header.file_count as usize {
            let off = r.u32()? as usize;
            let len = r.u32()? as usize;
            let stream_offset = r.u64()?;
            let size = r.u64()?;
            let path_hash = r.u64()?;
            let name = strings
                .get(off..off + len)
                .ok_or_else(|| FormatError::corrupt("pak toc", "string out of range"))?;
            let name = String::from_utf8(name.to_vec()).map_err(|_| FormatError::corrupt("pak toc", "path not utf-8"))?;
            index.insert(name.clone(), i);
            files.push(FileRecord { path: name, stream_offset, size, path_hash });
        }

        let chunk_dir = (header.flags & FLAG_SPLIT != 0).then(|| path.parent().unwrap_or(Path::new(".")).join(CHUNK_DIR));
        Ok(Self {
            path,
            file,
            chunks,
            files,
            index,
            cache: Mutex::new(ChunkCache { entries: Vec::new(), capacity: 6 }),
            chunk_dir,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn files(&self) -> &[FileRecord] {
        &self.files
    }
    pub fn chunks(&self) -> &[ChunkRecord] {
        &self.chunks
    }
    /// Chunk store folder if this pak uses the split layout.
    pub fn chunk_dir(&self) -> Option<&Path> {
        self.chunk_dir.as_deref()
    }
    pub fn file(&self, logical_path: &str) -> Option<&FileRecord> {
        self.index.get(logical_path).map(|&i| &self.files[i])
    }
    pub fn contains(&self, logical_path: &str) -> bool {
        self.index.contains_key(logical_path)
    }

    /// Reads a whole file.
    pub fn read(&self, logical_path: &str) -> io::Result<Vec<u8>> {
        let f = self.file(logical_path).ok_or_else(|| not_found(logical_path))?;
        self.read_stream(f.stream_offset, f.size as usize)
    }

    /// Reads `len` bytes of a file starting at `offset` (clamped to the file).
    pub fn read_range(&self, logical_path: &str, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let f = self.file(logical_path).ok_or_else(|| not_found(logical_path))?;
        if offset >= f.size {
            return Ok(Vec::new());
        }
        let len = len.min((f.size - offset) as usize);
        self.read_stream(f.stream_offset + offset, len)
    }

    fn read_stream(&self, start: u64, len: usize) -> io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        if len == 0 {
            return Ok(out);
        }
        let end = start + len as u64;
        // First chunk whose range contains `start`.
        let mut ci = self.chunks.partition_point(|c| c.stream_offset + c.raw_size as u64 <= start);
        while out.len() < len {
            let c = self.chunks.get(ci).ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "pak stream ended"))?;
            let data = self.chunk_data(ci as u32)?;
            let from = start.max(c.stream_offset) - c.stream_offset;
            let to = end.min(c.stream_offset + c.raw_size as u64) - c.stream_offset;
            out.extend_from_slice(&data[from as usize..to as usize]);
            ci += 1;
        }
        Ok(out)
    }

    fn chunk_data(&self, idx: u32) -> io::Result<Arc<Vec<u8>>> {
        if let Some(d) = self.cache.lock().unwrap().get(idx) {
            return Ok(d);
        }
        let c = self.chunks[idx as usize];
        let packed = match &self.chunk_dir {
            Some(dir) => {
                let p = dir.join(chunk_file_name(c.hash, c.codec));
                let data = std::fs::read(&p).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", p.display())))?;
                if data.len() != c.packed_size as usize {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{} has the wrong size", p.display())));
                }
                data
            }
            None => {
                let mut packed = vec![0u8; c.packed_size as usize];
                self.file.read_exact_at(&mut packed, c.packed_offset)?;
                packed
            }
        };
        let raw = match c.codec {
            Codec::Stored => packed,
            Codec::Zstd => zstd::bulk::decompress(&packed, c.raw_size as usize)?,
        };
        if raw.len() != c.raw_size as usize || xxh3_128(&raw) != c.hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("chunk {idx} of {} failed verification", self.path.display()),
            ));
        }
        let raw = Arc::new(raw);
        self.cache.lock().unwrap().put(idx, raw.clone());
        Ok(raw)
    }
}

fn not_found(p: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{p} not found in pak"))
}

#[cfg(windows)]
fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = file.seek_read(buf, offset)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "short read"));
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(unix)]
fn read_exact_at(file: &File, buf: &mut [u8], offset: u64) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(buf, offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_single() {
        roundtrip(false);
    }

    #[test]
    fn roundtrip_split() {
        roundtrip(true);
    }

    fn roundtrip(split: bool) {
        let dir = std::env::temp_dir().join(format!("d89pak-test-{}-{split}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("t.d89pak");

        // Pseudo-random big file (incompressible) + small text files.
        let mut big = vec![0u8; 9 << 20];
        let mut x = 0x1234_5678u32;
        for b in big.iter_mut() {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *b = x as u8;
        }
        let big = Arc::new(big);
        let mut w = PakWriter::new(PakWriteOptions { split, ..Default::default() });
        w.add("b/big.bin", PakSource::Bytes(big.clone()));
        w.add("a/hello.txt", PakSource::Bytes(Arc::new(b"hello world".to_vec())));
        w.add("c/zeros.bin", PakSource::Bytes(Arc::new(vec![0u8; 3 << 20])));
        let stats = w.finish(&out).unwrap();
        assert_eq!(stats.files, 3);

        let r = PakReader::open(&out).unwrap();
        assert_eq!(r.read("a/hello.txt").unwrap(), b"hello world");
        if !split {
            let m = PakReader::from_bytes("mem", std::fs::read(&out).unwrap()).unwrap();
            assert_eq!(&m.read("b/big.bin").unwrap()[..], &big[..]);
        }
        assert_eq!(&r.read("b/big.bin").unwrap()[..], &big[..]);
        assert_eq!(r.read_range("b/big.bin", 5_000_000, 100).unwrap(), &big[5_000_000..5_000_100]);
        assert_eq!(r.read("c/zeros.bin").unwrap().len(), 3 << 20);
        assert!(r.read("missing").is_err());
        if split {
            // The pak itself is index only; no chunk file above the limit.
            assert!(std::fs::metadata(&out).unwrap().len() < 64 << 10);
            let chunk_files: Vec<_> = std::fs::read_dir(dir.join(CHUNK_DIR)).unwrap().flatten().collect();
            assert!(chunk_files.len() >= 3);
            assert!(chunk_files.iter().all(|f| f.metadata().unwrap().len() <= MAX_CHUNK as u64));
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
