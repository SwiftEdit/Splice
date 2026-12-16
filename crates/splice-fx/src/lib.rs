//! Splice video effects, computed on the CPU in plain Rust.
//!
//! The viewer and the render call the same code with the same values, so
//! the preview matches the export. Sizes are percent of the picture height,
//! which keeps small preview frames and full-size render frames alike.

#[cfg(feature = "dynamic")]
use splice_deps as _;

pub mod blur;
pub mod buf;
pub mod color;
pub mod distort;
pub mod key;
pub mod retro;
pub mod stylize;

use buf::Buf;
use splice_core::{Clip, ColorAdjust, Fx, FxKind, Look};
use std::hash::{Hash, Hasher};

/// Everything that is done to one picture: colour, look, effects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recipe {
    pub look: Option<Look>,
    pub color: ColorAdjust,
    pub fx: Vec<Fx>,
    /// Clip-local time in seconds (moving effects).
    pub time: f32,
    /// Timeline frame (random choices of grain, glitch ...).
    pub frame: i64,
}

impl Recipe {
    /// The recipe of `clip` at timeline frame `f`, plus effects from a transition.
    pub fn for_clip(clip: &Clip, f: f64, fps: f64, extra: Vec<Fx>) -> Self {
        let mut fx: Vec<Fx> = clip.fx.iter().filter(|e| e.enabled).copied().collect();
        fx.extend(extra);
        Self { look: clip.look, color: clip.color, fx, time: ((f - clip.start as f64) / fps) as f32, frame: f.floor() as i64 }
    }

    pub fn is_empty(&self) -> bool {
        self.look.is_none_or(|l| l.amount <= 0.001) && self.color.is_neutral() && self.fx.iter().all(|e| !e.enabled)
    }

    /// Changes from frame to frame even when the source picture does not.
    pub fn animated(&self) -> bool {
        self.fx.iter().any(|e| e.enabled && e.kind.animated())
    }

    /// Hash of everything that changes the result (time only if it matters).
    pub fn key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if let Some(l) = self.look {
            l.kind.hash(&mut h);
            l.amount.to_bits().hash(&mut h);
        }
        let c = self.color;
        for v in [c.exposure, c.contrast, c.saturation, c.vibrance, c.temperature, c.tint, c.highlights, c.shadows, c.fade, c.hue] {
            v.to_bits().hash(&mut h);
        }
        for e in self.fx.iter().filter(|e| e.enabled) {
            e.kind.hash(&mut h);
            e.params.map(f32::to_bits).hash(&mut h);
        }
        if self.animated() {
            self.time.to_bits().hash(&mut h);
            self.frame.hash(&mut h);
        }
        h.finish()
    }
}

/// Applies `r` to an RGBA picture and returns the new pixels.
pub fn apply(rgba: &[u8], w: usize, h: usize, r: &Recipe) -> Vec<u8> {
    if r.is_empty() || w == 0 || h == 0 {
        return rgba.to_vec();
    }
    let mut b = Buf::from_rgba(rgba, w, h);
    color::grade(&mut b, r.look.as_ref(), &r.color);
    for e in r.fx.iter().filter(|e| e.enabled) {
        effect(&mut b, e, r.time, r.frame);
    }
    b.to_rgba()
}

/// One effect on a float picture.
pub fn effect(b: &mut Buf, e: &Fx, time: f32, frame: i64) {
    use FxKind::*;
    let p = e.params;
    match e.kind {
        GaussianBlur => {
            let r = b.ph(p[0]);
            blur::gaussian(b, r)
        }
        DirectionalBlur => blur::directional(b, p[0], p[1]),
        ZoomBlur => blur::zoom(b, p[0], p[1], p[2]),
        SpinBlur => blur::spin(b, p[0]),
        TiltShift => blur::tilt_shift(b, p[0], p[1], p[2]),
        Sharpen => blur::sharpen(b, p[0]),
        Dreamy => blur::dreamy(b, p[0], p[1]),
        Glow => blur::glow(b, p[0], p[1], p[2]),
        Exposure => color::exposure(b, p[0]),
        BlackWhite => color::black_white(b, p[0]),
        Sepia => color::sepia(b, p[0]),
        ColorTint => color::tint(b, p[0], p[1]),
        Duotone => color::duotone(b, p[0], p[1]),
        Invert => color::invert(b, p[0]),
        Posterize => color::posterize(b, p[0]),
        Thermal => color::thermal(b, p[0]),
        Vignette => stylize::vignette(b, p[0], p[1]),
        FilmGrain => stylize::grain(b, p[0], p[1], frame),
        Sketch => stylize::sketch(b, p[0]),
        Neon => stylize::neon(b, p[0], p[1]),
        Emboss => stylize::emboss(b, p[0]),
        Halftone => stylize::halftone(b, p[0]),
        Mosaic => stylize::mosaic(b, p[0]),
        Scanlines => stylize::scanlines(b, p[0], p[1]),
        Letterbox => stylize::letterbox(b, p[0]),
        Crop => stylize::crop(b, p[0], p[1], p[2], p[3]),
        Mirror => distort::mirror(b, p[0]),
        Kaleidoscope => distort::kaleidoscope(b, p[0], p[1]),
        Wave => distort::wave(b, p[0], p[1], p[2], time),
        Ripple => distort::ripple(b, p[0], p[1], p[2], time),
        Swirl => distort::swirl(b, p[0], p[1]),
        Fisheye => distort::fisheye(b, p[0]),
        Shake => distort::shake(b, p[0], p[1], time),
        ChromaticAberration => distort::chromatic(b, p[0]),
        RgbSplit => distort::rgb_split(b, p[0], p[1]),
        Glitch => retro::glitch(b, p[0], p[1], time),
        Vhs => retro::vhs(b, p[0], time, frame),
        OldFilm => retro::old_film(b, p[0], frame),
        Crt => retro::crt(b, p[0], frame),
        NightVision => retro::night_vision(b, p[0], frame),
        LightLeak => retro::light_leak(b, p[0], p[1], time),
        Flicker => retro::flicker(b, p[0], p[1], time),
        ChromaKey => key::chroma(b, p[0], p[1], p[2], p[3]),
        LumaKey => key::luma_key(b, p[0], p[1], p[2]),
        Burn => retro::burn(b, p[0], p[1], p[2]),
        Dither => stylize::dither(b, p[0]),
    }
}

#[cfg(test)]
mod tests;
