use crate::AudioBuffer;
use splice_core::SAMPLE_RATE;

/// Peak envelope used to draw waveforms on the timeline.
#[derive(Debug, Default, Clone)]
pub struct Waveform {
    /// Samples per bucket.
    pub bucket: usize,
    /// Peak (0..=1) per bucket for each channel.
    pub channels: Vec<Vec<f32>>,
}

impl Waveform {
    /// 200 buckets per second – detailed enough for frame-level zoom.
    pub fn from_audio(audio: &AudioBuffer) -> Self {
        let bucket = (SAMPLE_RATE / 200) as usize;
        let n = audio.frames().div_ceil(bucket);
        let channels = (0..audio.channels)
            .map(|ch| {
                (0..n)
                    .map(|b| {
                        let end = ((b + 1) * bucket).min(audio.frames());
                        (b * bucket..end).map(|f| audio.sample(f, ch).abs()).fold(0.0, f32::max)
                    })
                    .collect()
            })
            .collect();
        Self { bucket, channels }
    }

    /// Peak for a time range (seconds), mixed over the given channels.
    pub fn peak(&self, ch: usize, from: f64, to: f64) -> f32 {
        let Some(data) = self.channels.get(ch) else { return 0.0 };
        let rate = SAMPLE_RATE as f64 / self.bucket as f64;
        let a = ((from * rate).floor().max(0.0) as usize).min(data.len());
        let b = ((to * rate).ceil().max(0.0) as usize).clamp(a, data.len());
        if a == b {
            return data.get(a).copied().unwrap_or(0.0);
        }
        data[a..b].iter().copied().fold(0.0, f32::max)
    }
}
