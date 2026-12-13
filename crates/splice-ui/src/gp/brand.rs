//! Brand assets for GPUI: the logo as a GPU image, wordmark, gradient bar.

use super::paint::Painter;
use super::{fonts, theme};
use egui::emath::{vec2, Align2, Pos2, Rect};
use gpui::{RenderImage, SharedString};
use std::sync::{Arc, OnceLock};

pub use crate::brand::{version_label, PRODUCT, VENDOR, VERSION};

/// RGBA (straight alpha) pixels → GPUI image (BGRA).
pub fn render_image(width: u32, height: u32, rgba: &[u8]) -> Arc<RenderImage> {
    let mut bgra = rgba.to_vec();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let buf = image::RgbaImage::from_raw(width, height, bgra).expect("pixel buffer matches size");
    Arc::new(RenderImage::new(vec![image::Frame::new(buf)]))
}

/// The logo, rendered once at 512 px.
pub fn logo() -> Arc<RenderImage> {
    static LOGO: OnceLock<Arc<RenderImage>> = OnceLock::new();
    LOGO.get_or_init(|| {
        let img = crate::brand::logo_image(512);
        let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
        render_image(512, 512, &rgba)
    })
    .clone()
}

/// Window / taskbar icon pixels (RGBA, 256²).
pub fn window_icon() -> Arc<image::RgbaImage> {
    let icon = crate::brand::window_icon();
    Arc::new(image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba).expect("icon size"))
}

/// "Splice" wordmark with "by SwiftEdit" underneath, anchored left-center.
pub fn paint_wordmark(p: &mut Painter, left_center: Pos2, size: f32) -> Rect {
    let title = p.text(left_center, Align2::LEFT_BOTTOM, PRODUCT, &fonts::semibold(size), theme::TEXT);
    let by: SharedString = format!("by {VENDOR}").into();
    let by = p.text(left_center + vec2(2.0, 2.0), Align2::LEFT_TOP, by, &fonts::regular(size * 0.36), theme::TEXT_DIM);
    title.union(by)
}

/// Thin orange→pink gradient bar used as brand accent.
pub fn paint_gradient_bar(p: &mut Painter, rect: Rect) {
    p.gradient_h(rect, &[theme::ACCENT_SOFT.into(), theme::ACCENT.into(), theme::ACCENT_HOT.into()]);
}
