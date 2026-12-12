//! Renders the Splice logo into PNGs and a multi-size Windows `.ico`.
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
    println!("icons written to {}", out.display());
}

/// Straight (un-premultiplied) RGBA pixels of the logo at `size`.
fn render(size: u32) -> Vec<u8> {
    splice_ui::brand::logo_image(size).pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect()
}
