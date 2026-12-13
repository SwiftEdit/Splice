//! Renders the Splice logo into PNGs, a multi-size Windows `.ico` and a
//! macOS `.icns`.
//!
//! `cargo run -p splice-ui --example export_icons -- assets/brand`

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::ExtendedColorType;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "assets/brand".into()));
    std::fs::create_dir_all(&out).expect("output dir");
    let mut frames = Vec::new();
    for size in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        let rgba = render(size);
        let frame = IcoFrame::as_png(&rgba, size, size, ExtendedColorType::Rgba8).expect("ico frame");
        frames.push(frame);
        if [32, 64, 128, 256].contains(&size) {
            image::save_buffer(out.join(format!("splice-{size}.png")), &rgba, size, size, ExtendedColorType::Rgba8)
                .expect("png");
        }
    }
    image::save_buffer(out.join("splice-512.png"), &render(512), 512, 512, ExtendedColorType::Rgba8).expect("png");
    let file = std::fs::File::create(out.join("splice.ico")).expect("ico file");
    IcoEncoder::new(file).encode_images(&frames).expect("ico");
    std::fs::write(out.join("splice.icns"), icns()).expect("icns");
    println!("icons written to {}", out.display());
}

/// Straight (un-premultiplied) RGBA pixels of the logo at `size`.
fn render(size: u32) -> Vec<u8> {
    splice_ui::brand::logo_image(size).pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect()
}

/// macOS icon: PNG entries of the padded logo (macOS icons leave ~10 %
/// space around the artwork so they match the other Dock icons).
fn icns() -> Vec<u8> {
    let entries = [(*b"icp4", 16u32), (*b"icp5", 32), (*b"icp6", 64), (*b"ic07", 128), (*b"ic08", 256), (*b"ic09", 512), (*b"ic10", 1024), (*b"ic11", 32), (*b"ic12", 64), (*b"ic13", 256), (*b"ic14", 512)];
    let mut body = Vec::new();
    for (kind, size) in entries {
        let png = png_bytes(&padded(size), size);
        body.extend_from_slice(&kind);
        body.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn padded(size: u32) -> Vec<u8> {
    let inner = ((size as f32) * 0.8).round() as u32;
    let off = (size - inner) / 2;
    let logo = render(inner);
    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..inner {
        let src = (y * inner * 4) as usize;
        let dst = (((y + off) * size + off) * 4) as usize;
        px[dst..dst + (inner * 4) as usize].copy_from_slice(&logo[src..src + (inner * 4) as usize]);
    }
    px
}

fn png_bytes(rgba: &[u8], size: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut buf), rgba, size, size, ExtendedColorType::Rgba8).expect("png");
    buf
}
