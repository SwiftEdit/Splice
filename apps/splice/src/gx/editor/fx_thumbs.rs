//! Effects library previews rendered with the real effect code (GPUI version
//! of `crate::editor::fx_preview`): cached thumbnails, a live one for the
//! hovered item, a few new thumbnails per frame.

use super::effects_preview::now;
use crate::editor::effects::Effect;
use crate::editor::fx_preview::{render, samples, H, W};
use gpui::{RenderImage, Window};
use splice_ui::gp::brand::render_image;
use splice_ui::gp::paint::Painter;
use splice_ui::gp::Rect;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// New thumbnails per frame (the rest follow in the next frames).
const PER_FRAME: usize = 6;

#[derive(Default)]
struct Thumbs {
    images: HashMap<String, Arc<RenderImage>>,
    live: Option<Arc<RenderImage>>,
    samples: Option<(Vec<u8>, Vec<u8>)>,
    budget: usize,
}

thread_local! {
    static THUMBS: RefCell<Thumbs> = RefCell::default();
}

/// Call once per frame before painting the library.
pub fn new_frame() {
    THUMBS.with_borrow_mut(|t| t.budget = PER_FRAME);
}

/// Paints the preview of `fx` into `r`. False = no rendered preview for it.
pub fn paint(p: &mut Painter, r: Rect, fx: Effect, hovered: bool) -> bool {
    if !matches!(fx, Effect::Transition(_) | Effect::Filter(_) | Effect::Video(_)) {
        return false;
    }
    THUMBS.with_borrow_mut(|th| {
        let (a, b) = th.samples.get_or_insert_with(samples).clone();
        if hovered {
            let time = now() as f32;
            let (phase, wipe) = match fx {
                Effect::Transition(_) => (((time % 1.6) / 1.2).min(1.0), None),
                Effect::Video(k) if k.animated() => ((time * 0.5) % 1.0, None),
                _ => (0.5, Some(0.5 + 0.45 * (time * 2.0).sin())),
            };
            if let Some(px) = render(&a, &b, fx, phase, wipe) {
                let img = render_image(W as u32, H as u32, &px);
                p.image(&img, r, 0.0);
                replace(&mut th.live, Some(img), p.window);
            }
            p.window.request_animation_frame();
            return true;
        }
        let key = format!("{fx:?}");
        if !th.images.contains_key(&key) {
            if th.budget == 0 {
                p.window.request_animation_frame();
                p.rect_filled(r, 2.0, gpui::rgb(0x1e1e1e));
                return true;
            }
            th.budget -= 1;
            let phase = if matches!(fx, Effect::Transition(_)) { 0.42 } else { 0.4 };
            if let Some(px) = render(&a, &b, fx, phase, None) {
                th.images.insert(key.clone(), render_image(W as u32, H as u32, &px));
            }
        }
        if let Some(img) = th.images.get(&key) {
            p.image(img, r, 0.0);
        }
        true
    })
}

/// Stores `new` and frees the GPU memory of the image it replaces.
fn replace(slot: &mut Option<Arc<RenderImage>>, new: Option<Arc<RenderImage>>, window: &mut Window) {
    if let Some(old) = std::mem::replace(slot, new) {
        let _ = window.drop_image(old);
    }
}
