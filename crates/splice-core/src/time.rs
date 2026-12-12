use serde::{Deserialize, Serialize};

/// Internal audio sample rate of the engine (Hz).
pub const SAMPLE_RATE: u32 = 48_000;

/// A frame rate as a rational number (e.g. 30000/1001).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameRate {
    pub num: u32,
    pub den: u32,
}

impl FrameRate {
    pub const FPS_24: Self = Self { num: 24, den: 1 };
    pub const FPS_25: Self = Self { num: 25, den: 1 };
    pub const FPS_30: Self = Self { num: 30, den: 1 };
    pub const FPS_50: Self = Self { num: 50, den: 1 };
    pub const FPS_60: Self = Self { num: 60, den: 1 };

    pub fn new(num: u32, den: u32) -> Self {
        Self { num: num.max(1), den: den.max(1) }
    }

    pub fn as_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// Nominal integer frames per second used for timecode display.
    pub fn nominal(self) -> i64 {
        self.as_f64().round().max(1.0) as i64
    }

    pub fn frame_to_secs(self, frame: i64) -> f64 {
        frame as f64 * self.den as f64 / self.num as f64
    }

    pub fn secs_to_frame(self, secs: f64) -> i64 {
        (secs * self.as_f64()).floor() as i64
    }

    pub fn frame_to_sample(self, frame: i64) -> i64 {
        frame * SAMPLE_RATE as i64 * self.den as i64 / self.num as i64
    }

    pub fn sample_to_frame(self, sample: i64) -> i64 {
        (sample * self.num as i64).div_euclid(SAMPLE_RATE as i64 * self.den as i64)
    }

    pub fn label(self) -> String {
        if self.den == 1 {
            format!("{}", self.num)
        } else {
            format!("{:.3}", self.as_f64())
        }
    }
}

/// Timecode formatting helper (`HH:MM:SS:FF`).
pub struct Timecode;

impl Timecode {
    /// Formats a frame number with an optional start offset in hours
    /// (professional timelines usually start at 01:00:00:00).
    pub fn format(frame: i64, rate: FrameRate, start_hour: i64) -> String {
        let fps = rate.nominal();
        let total = frame.max(0) + start_hour * 3600 * fps;
        let ff = total % fps;
        let secs = total / fps;
        format!("{:02}:{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60, ff)
    }

    /// Short `MM:SS` / `H:MM:SS` duration label.
    pub fn duration(secs: f64) -> String {
        let s = secs.max(0.0).round() as i64;
        if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
        } else {
            format!("{:02}:{:02}", s / 60, s % 60)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_roundtrip() {
        let r = FrameRate::FPS_25;
        assert_eq!(Timecode::format(0, r, 1), "01:00:00:00");
        assert_eq!(Timecode::format(25 * 61 + 3, r, 0), "00:01:01:03");
    }

    #[test]
    fn samples_and_frames() {
        let r = FrameRate::FPS_30;
        assert_eq!(r.frame_to_sample(30), 48_000);
        assert_eq!(r.sample_to_frame(48_000 + 1599), 30);
        assert_eq!(r.sample_to_frame(48_000 + 1600), 31);
    }
}
