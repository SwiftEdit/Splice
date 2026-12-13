use super::*;
use splice_core::LookKind;

fn picture(w: usize, h: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            v.extend([(x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) % 64 * 4) as u8, 255]);
        }
    }
    v
}

#[test]
fn every_effect_and_look_runs_at_any_size() {
    for (w, h) in [(1, 1), (3, 2), (64, 36), (320, 180)] {
        let src = picture(w, h);
        for (_, kinds) in FxKind::GROUPS {
            for k in kinds.iter().copied() {
                let r = Recipe { fx: vec![Fx::new(k)], time: 1.3, frame: 31, ..Default::default() };
                let out = apply(&src, w, h, &r);
                assert_eq!(out.len(), src.len(), "{k:?}");
            }
        }
        for (_, looks) in LookKind::GROUPS {
            for l in looks.iter().copied() {
                let r = Recipe { look: Some(Look { kind: l, amount: 1.0 }), ..Default::default() };
                assert_eq!(apply(&src, w, h, &r).len(), src.len());
            }
        }
    }
}

#[test]
fn neutral_recipe_keeps_the_picture() {
    let src = picture(40, 20);
    let mut r = Recipe::default();
    assert!(r.is_empty());
    assert_eq!(apply(&src, 40, 20, &r), src);
    r.fx.push(Fx::with(FxKind::Exposure, &[0.0]));
    assert_eq!(apply(&src, 40, 20, &r), src);
}

#[test]
fn blur_looks_the_same_at_every_resolution() {
    // A vertical edge blurred by 5 % of the height: the ramp width in
    // percent of the picture is the same in a small and a large frame.
    let ramp = |w: usize, h: usize| {
        let mut px = Vec::new();
        for _ in 0..h {
            for x in 0..w {
                let v = if x < w / 2 { 0 } else { 255 };
                px.extend([v, v, v, 255]);
            }
        }
        let out = apply(&px, w, h, &Recipe { fx: vec![Fx::with(FxKind::GaussianBlur, &[5.0])], ..Default::default() });
        let row = &out[(h / 2) * w * 4..(h / 2 + 1) * w * 4];
        row.chunks(4).filter(|p| p[0] > 20 && p[0] < 235).count() as f32 / h as f32
    };
    let (small, large) = (ramp(192, 108), ramp(768, 432));
    assert!((small - large).abs() < 0.02, "{small} vs {large}");
}

#[test]
fn luma_key_and_dither_ends_are_complete() {
    let src = picture(32, 32);
    let alpha = |fx: Fx| apply(&src, 32, 32, &Recipe { fx: vec![fx], ..Default::default() }).chunks(4).map(|p| p[3] as u32).sum::<u32>();
    assert_eq!(alpha(Fx::with(FxKind::LumaKey, &[1.1, 0.1, 0.0])), 0);
    assert_eq!(alpha(Fx::with(FxKind::LumaKey, &[-0.1, 0.1, 0.0])), 32 * 32 * 255);
    assert_eq!(alpha(Fx::with(FxKind::Dither, &[0.0])), 0);
    assert_eq!(alpha(Fx::with(FxKind::Dither, &[1.0])), 32 * 32 * 255);
}

#[test]
fn key_changes_with_time_only_for_moving_effects() {
    let mut r = Recipe { fx: vec![Fx::new(FxKind::GaussianBlur)], ..Default::default() };
    let k = r.key();
    r.time = 2.0;
    assert_eq!(k, r.key());
    r.fx.push(Fx::new(FxKind::FilmGrain));
    let k = r.key();
    r.time = 3.0;
    assert_ne!(k, r.key());
}
