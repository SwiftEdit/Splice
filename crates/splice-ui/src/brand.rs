//! Splice brand assets: logo (SVG rendered with resvg) and wordmark.

use crate::{fonts, theme};
use egui::{Align2, Color32, ColorImage, Painter, Pos2, TextureHandle, TextureOptions};

pub const LOGO_SVG: &[u8] = include_bytes!("../../../assets/brand/splice-logo.svg");
pub const PRODUCT: &str = "Splice";
pub const VENDOR: &str = "SwiftEdit";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// CI build number (`SPLICE_BUILD`), absent in local builds.
pub const BUILD: Option<&str> = option_env!("SPLICE_BUILD");

/// "0.1.0 (build 7)", or "0.1.0" for local builds.
pub fn version_label() -> String {
    match BUILD {
        Some(b) => format!("{VERSION} (build {b})"),
        None => VERSION.to_string(),
    }
}

/// Rasterises the logo to a square RGBA image.
pub fn logo_image(size: u32) -> ColorImage {
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(LOGO_SVG, &opts).expect("valid logo svg");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    ColorImage::from_rgba_premultiplied([size as usize, size as usize], pixmap.data())
}

/// Window / taskbar icon.
pub fn window_icon() -> egui::IconData {
    let img = logo_image(256);
    let rgba = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    egui::IconData { rgba, width: 256, height: 256 }
}

/// Logo texture (cached per context).
pub fn logo_texture(ctx: &egui::Context) -> TextureHandle {
    let id = egui::Id::unique("splice-logo-texture");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    // Mipmaps, so the 512 px render stays smooth at icon sizes.
    let opts = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
    let t = ctx.load_texture("splice-logo", logo_image(512), opts);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// "Splice" wordmark with "by SwiftEdit" underneath, anchored left-center.
pub fn paint_wordmark(painter: &Painter, left_center: Pos2, size: f32) -> egui::Rect {
    let title = painter.text(left_center, Align2::LEFT_BOTTOM, PRODUCT, fonts::semibold(size), theme::TEXT);
    let by = painter.text(
        left_center + egui::vec2(2.0, 2.0),
        Align2::LEFT_TOP,
        format!("by {VENDOR}"),
        fonts::regular(size * 0.36),
        theme::TEXT_DIM,
    );
    title.union(by)
}

/// Thin orange→pink gradient bar used as brand accent.
pub fn paint_gradient_bar(painter: &Painter, rect: egui::Rect) {
    let mut mesh = egui::Mesh::default();
    let (a, b) = (theme::ACCENT_SOFT, theme::ACCENT_HOT);
    let mid = theme::ACCENT;
    let xs = [rect.left(), rect.center().x, rect.right()];
    let cs: [Color32; 3] = [a, mid, b];
    for (i, (x, c)) in xs.iter().zip(cs).enumerate() {
        mesh.colored_vertex(Pos2::new(*x, rect.top()), c);
        mesh.colored_vertex(Pos2::new(*x, rect.bottom()), c);
        if i > 0 {
            let k = (i as u32) * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(mesh);
}
