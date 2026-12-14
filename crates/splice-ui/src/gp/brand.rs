//! Brand assets for GPUI: the logo as a GPU image, wordmark, gradient bar.

use super::paint::Painter;
use super::{fonts, theme};
use egui::emath::{vec2, Align2, Pos2, Rect};
use gpui::{RenderImage, SharedString};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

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

/// The logo rendered at `size` × `size` device pixels (cached per size).
/// GPUI scales images without mipmaps, so a big render shrunk to icon size
/// looks ragged; each place draws one rendered at its own size instead.
pub fn logo_px(size: u32) -> Arc<RenderImage> {
    static CACHE: OnceLock<Mutex<HashMap<u32, Arc<RenderImage>>>> = OnceLock::new();
    let size = size.clamp(8, 1024);
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    cache
        .entry(size)
        .or_insert_with(|| {
            let img = crate::brand::logo_image(size);
            let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
            render_image(size, size, &rgba)
        })
        .clone()
}

/// The logo for a `side` px (logical) square in `window`.
pub fn logo(window: &gpui::Window, side: f32) -> Arc<RenderImage> {
    logo_px((side * window.scale_factor()).round() as u32)
}

/// Paints the logo sharp into `r`.
pub fn paint_logo(p: &mut Painter, r: Rect) {
    let img = logo(p.window, r.width());
    p.image(&img, r, 0.0);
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
