//! The file's time base: 705,600,000 ticks per second, so every common frame
//! rate (23.976 to 120, NTSC included) and sample rate is a whole number of
//! ticks. The editor works in timeline frames; files store ticks, so a
//! project's times don't depend on its frame rate.

use crate::{Clip, FrameRate, Timeline};

pub const TICKS_PER_SECOND: i64 = 705_600_000;

pub fn frames_to_ticks(frames: i64, rate: FrameRate) -> i64 {
    (frames as i128 * TICKS_PER_SECOND as i128 * rate.den as i128 / rate.num.max(1) as i128) as i64
}

/// Nearest frame.
pub fn ticks_to_frames(ticks: i64, rate: FrameRate) -> i64 {
    let num = ticks as i128 * rate.num as i128;
    let den = TICKS_PER_SECOND as i128 * rate.den.max(1) as i128;
    let (q, r) = (num.div_euclid(den), num.rem_euclid(den));
    (if r * 2 >= den { q + 1 } else { q }) as i64
}

/// Applies `f` to every time of `clip` (all in timeline frames in memory).
pub fn map_clip(clip: &mut Clip, f: &impl Fn(i64) -> i64) {
    clip.start = f(clip.start);
    clip.duration = f(clip.duration);
    clip.source_in = f(clip.source_in);
    clip.fade_in = f(clip.fade_in);
    clip.fade_out = f(clip.fade_out);
    if let Some(t) = &mut clip.transition {
        t.duration = f(t.duration);
    }
    for (_, keys) in &mut clip.anim.curves {
        for k in keys {
            k.frame = f(k.frame);
        }
    }
}

/// Timeline with frames turned into ticks (for writing).
pub fn to_ticks(tl: &Timeline) -> Timeline {
    let mut tl = tl.clone();
    let rate = tl.rate;
    tl.clips.iter_mut().for_each(|c| map_clip(c, &|v| frames_to_ticks(v, rate)));
    tl
}

/// Timeline with ticks turned back into frames (after reading).
pub fn to_frames(mut tl: Timeline) -> Timeline {
    let rate = tl.rate;
    tl.clips.iter_mut().for_each(|c| map_clip(c, &|v| ticks_to_frames(v, rate)));
    tl
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_rates_are_whole_ticks() {
        for (num, den) in [(24000, 1001), (24, 1), (25, 1), (30000, 1001), (30, 1), (50, 1), (60000, 1001), (60, 1), (120, 1)] {
            assert_eq!(TICKS_PER_SECOND * den % num, 0, "{num}/{den}");
        }
        for rate in [44_100, 48_000, 96_000] {
            assert_eq!(TICKS_PER_SECOND % rate, 0);
        }
    }

    #[test]
    fn frames_round_trip() {
        for rate in [FrameRate::new(30000, 1001), FrameRate::FPS_25, FrameRate::new(24000, 1001)] {
            for f in [-7, 0, 1, 29, 1798, 123_456] {
                assert_eq!(ticks_to_frames(frames_to_ticks(f, rate), rate), f);
            }
        }
    }
}
