//! Effects a transition puts on its two pictures (blur, glitch, light ...)
//! on top of the geometry from `shapes`. Same values in viewer and render.

use crate::fx_kind::{Fx, FxKind};
use crate::TransitionKind;

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Effects on picture A and picture B at progress `t` (0..1).
pub fn source_fx(kind: TransitionKind, t: f32) -> (Vec<Fx>, Vec<Fx>) {
    use FxKind as F;
    use TransitionKind::*;
    let t = t.clamp(0.0, 1.0);
    let bell = (std::f32::consts::PI * t).sin().max(0.0);
    let both = |fx: Fx| (vec![fx], vec![fx]);
    let (a, b) = match kind {
        GreyFade => (vec![Fx::with(F::BlackWhite, &[smooth(0.0, 0.5, t)])], vec![Fx::with(F::BlackWhite, &[1.0 - smooth(0.5, 1.0, t)])]),
        DitherDissolve => (vec![], vec![Fx::with(F::Dither, &[t])]),
        LumaFade => (vec![], vec![Fx::with(F::LumaKey, &[1.1 - 1.2 * t, 0.1, 0.0])]),
        BlurDissolve => (vec![Fx::with(F::GaussianBlur, &[8.0 * (2.0 * t).min(1.0)])], vec![Fx::with(F::GaussianBlur, &[8.0 * (2.0 - 2.0 * t).min(1.0)])]),
        ZoomBlurIn | ZoomBlurOut => both(Fx::with(F::ZoomBlur, &[0.6 * bell, 0.0, 0.0])),
        SpinBlur => both(Fx::with(F::SpinBlur, &[25.0 * bell])),
        LightFlash => (vec![Fx::with(F::Exposure, &[3.0 * smooth(0.0, 0.5, t)])], vec![Fx::with(F::Exposure, &[3.0 * (1.0 - smooth(0.5, 1.0, t))])]),
        FilmBurn => both(Fx::with(F::Burn, &[bell, t, 0.0])),
        LightLeak => both(Fx::with(F::Burn, &[0.9 * bell, t, 1.0])),
        Glitch => both(Fx::with(F::Glitch, &[bell, 12.0])),
        RgbSplit => both(Fx::with(F::RgbSplit, &[5.0 * bell, 0.0])),
        Pixelate => (vec![Fx::with(F::Mosaic, &[8.0 * smooth(0.0, 0.5, t)])], vec![Fx::with(F::Mosaic, &[8.0 * (1.0 - smooth(0.5, 1.0, t))])]),
        Ripple => both(Fx::with(F::Ripple, &[3.0 * bell, 14.0, 0.0])),
        Wave => both(Fx::with(F::Wave, &[3.0 * bell, 5.0, 0.0])),
        Swirl => (vec![Fx::with(F::Swirl, &[540.0 * t, 0.8])], vec![Fx::with(F::Swirl, &[-540.0 * (1.0 - t), 0.8])]),
        Shake => {
            let s = vec![Fx::with(F::Shake, &[4.0 * bell, 14.0]), Fx::with(F::DirectionalBlur, &[2.0 * bell, 0.0])];
            (s.clone(), s)
        }
        WhipLeft | WhipRight => both(Fx::with(F::DirectionalBlur, &[10.0 * bell, 0.0])),
        WhipUp | WhipDown => both(Fx::with(F::DirectionalBlur, &[10.0 * bell, 90.0])),
        _ => (vec![], vec![]),
    };
    (a, b)
}
