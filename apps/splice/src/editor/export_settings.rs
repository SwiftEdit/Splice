//! What a render produces: presets (video or sound only), resolution, and
//! bitrates picked from common values with a plain description of each.
//! Shared by both frontends' Deliver page.

use splice_core::{ChannelLayout, Project};
use std::path::PathBuf;

pub struct Preset {
    pub name: &'static str,
    /// Renders sound only (no picture).
    pub audio_only: bool,
    container: &'static str,
    video_codec: &'static str,
    audio_codec: &'static str,
    audio_kbps: u32,
    /// Video bitrate as bits per pixel and frame (scaled to the picture).
    bpp: f64,
    layout: Option<ChannelLayout>,
}

pub const PRESETS: [Preset; 8] = [
    Preset { name: "H.264 Master", audio_only: false, container: "mp4", video_codec: "libx264", audio_codec: "aac", audio_kbps: 320, bpp: 0.25, layout: None },
    Preset { name: "H.265 / HEVC", audio_only: false, container: "mp4", video_codec: "libx265", audio_codec: "aac", audio_kbps: 320, bpp: 0.12, layout: None },
    Preset { name: "ProRes 422", audio_only: false, container: "mov", video_codec: "prores_ks", audio_codec: "pcm_s24le", audio_kbps: 0, bpp: 0.0, layout: None },
    Preset { name: "YouTube", audio_only: false, container: "mp4", video_codec: "libx264", audio_codec: "aac", audio_kbps: 320, bpp: 0.16, layout: Some(ChannelLayout::Stereo) },
    Preset { name: "WAV", audio_only: true, container: "wav", video_codec: "", audio_codec: "pcm_s24le", audio_kbps: 0, bpp: 0.0, layout: None },
    Preset { name: "MP3", audio_only: true, container: "mp3", video_codec: "", audio_codec: "libmp3lame", audio_kbps: 320, bpp: 0.0, layout: Some(ChannelLayout::Stereo) },
    Preset { name: "AAC / M4A", audio_only: true, container: "m4a", video_codec: "", audio_codec: "aac", audio_kbps: 256, bpp: 0.0, layout: None },
    Preset { name: "FLAC", audio_only: true, container: "flac", video_codec: "", audio_codec: "flac", audio_kbps: 0, bpp: 0.0, layout: None },
];

/// Video bitrates offered, in kbit/s.
pub const VIDEO_KBPS: &[u32] = &[1_000, 2_000, 3_000, 4_000, 5_000, 6_000, 8_000, 10_000, 12_000, 15_000, 20_000, 25_000, 30_000, 40_000, 50_000, 60_000, 80_000, 100_000, 120_000, 150_000];
/// Audio bitrates offered, in kbit/s.
pub const AUDIO_KBPS: &[u32] = &[96, 128, 160, 192, 256, 320, 384, 512];
/// Sample rates offered, in Hz.
pub const SAMPLE_RATES: &[u32] = &[44_100, 48_000, 88_200, 96_000];

/// "44.1 kHz", "48 kHz".
pub fn rate_hz_label(hz: u32) -> String {
    let k = hz as f64 / 1000.0;
    if k.fract() == 0.0 { format!("{k:.0} kHz") } else { format!("{k:.1} kHz") }
}

/// Output heights offered below the timeline's own size.
const HEIGHTS: &[u32] = &[2160, 1440, 1080, 720, 540, 480, 360];

#[derive(Clone, Debug)]
pub struct ExportSettings {
    pub preset: usize,
    pub audio_only: bool,
    pub file_name: String,
    pub folder: PathBuf,
    pub container: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub audio_kbps: u32,
    /// Output sample rate in Hz (the mix itself runs at 48 kHz).
    pub sample_rate: u32,
    pub video_kbps: u32,
    pub width: u32,
    pub height: u32,
    pub audio_layout: ChannelLayout,
    /// The timeline's size and frame rate (for resolutions and sizes).
    source: (u32, u32, f64),
    /// Timeline length in seconds (for the size estimate).
    seconds: f64,
}

/// Nearest value of `stops` (on a log scale).
pub fn nearest(stops: &[u32], v: u32) -> usize {
    let d = |s: u32| ((s as f64).ln() - (v.max(1) as f64).ln()).abs();
    (0..stops.len()).min_by(|&a, &b| d(stops[a]).total_cmp(&d(stops[b]))).unwrap_or(0)
}

/// "8 Mbit/s", "320 kbit/s".
pub fn rate_label(kbps: u32) -> String {
    if kbps >= 1000 {
        let m = kbps as f64 / 1000.0;
        if m.fract() == 0.0 { format!("{m:.0} Mbit/s") } else { format!("{m:.1} Mbit/s") }
    } else {
        format!("{kbps} kbit/s")
    }
}

/// "312 MB", "1.4 GB".
fn size_label(bytes: f64) -> String {
    if bytes >= 1e9 {
        format!("{:.1} GB", bytes / 1e9)
    } else {
        format!("{:.0} MB", (bytes / 1e6).max(1.0))
    }
}

impl ExportSettings {
    pub fn for_project(p: &Project) -> Self {
        let tl = &p.timeline;
        let mut s = Self {
            preset: 0,
            audio_only: false,
            file_name: p.name.clone(),
            folder: dirs::video_dir().unwrap_or_else(crate::settings::documents_dir),
            container: String::new(),
            video_codec: String::new(),
            audio_codec: String::new(),
            audio_kbps: 0,
            sample_rate: 48_000,
            video_kbps: 0,
            width: tl.width,
            height: tl.height,
            audio_layout: tl.master_layout,
            source: (tl.width, tl.height, tl.rate.as_f64()),
            seconds: tl.rate.frame_to_secs(tl.duration()),
        };
        s.apply_preset(0);
        if s.audio_layout == ChannelLayout::Mono {
            s.audio_layout = ChannelLayout::Stereo;
        }
        s
    }

    /// Keeps the size estimate and resolutions in step with the timeline.
    pub fn follow(&mut self, p: &Project) {
        let tl = &p.timeline;
        self.seconds = tl.rate.frame_to_secs(tl.duration());
        self.source = (tl.width, tl.height, tl.rate.as_f64());
    }

    /// Sample rates the rendered codec takes (MP3 stops at 48 kHz).
    pub fn sample_rates(&self) -> Vec<u32> {
        let mp3 = self.audio_codec_for_layout().0 == "libmp3lame";
        SAMPLE_RATES.iter().copied().filter(|&r| !mp3 || r <= 48_000).collect()
    }

    /// The sample rate as rendered: the chosen one, or the nearest the
    /// codec takes.
    pub fn effective_sample_rate(&self) -> u32 {
        let rates = self.sample_rates();
        if rates.contains(&self.sample_rate) { self.sample_rate } else { *rates.last().unwrap_or(&48_000) }
    }

    /// What the sample rate means.
    pub fn sample_rate_hint(&self) -> &'static str {
        match self.effective_sample_rate() {
            44_100 => "CD and music streaming",
            48_000 => "Standard for video",
            _ => "High resolution: bigger files, for further processing",
        }
    }

    pub fn apply_preset(&mut self, i: usize) {
        let p = &PRESETS[i];
        self.preset = i;
        self.audio_only = p.audio_only;
        self.container = p.container.into();
        self.video_codec = p.video_codec.into();
        self.audio_codec = p.audio_codec.into();
        self.audio_kbps = p.audio_kbps;
        if let Some(l) = p.layout {
            self.audio_layout = l;
        }
        self.suggest_video_rate();
    }

    /// The preset's bitrate for the current picture size.
    fn suggest_video_rate(&mut self) {
        let bpp = PRESETS[self.preset].bpp;
        let kbps = self.width as f64 * self.height as f64 * self.source.2 * bpp / 1000.0;
        self.video_kbps = VIDEO_KBPS[nearest(VIDEO_KBPS, kbps as u32)];
    }

    /// Output sizes: the timeline's own, then smaller common heights.
    pub fn resolutions(&self) -> Vec<(u32, u32)> {
        let (w, h, _) = self.source;
        let even = |v: f64| ((v.round() as u32).max(2) + 1) & !1;
        let mut v = vec![(w, h)];
        v.extend(HEIGHTS.iter().filter(|&&nh| nh < h).map(|&nh| (even(w as f64 * nh as f64 / h as f64), nh)));
        v
    }

    pub fn set_resolution(&mut self, (w, h): (u32, u32)) {
        (self.width, self.height) = (w, h);
        self.suggest_video_rate();
    }

    /// Whether the video bitrate can be set (ProRes sets its own).
    pub fn has_video_rate(&self) -> bool {
        !self.audio_only && self.video_codec != "prores_ks"
    }

    /// Whether the audio bitrate can be set (lossless formats have none).
    pub fn has_audio_rate(&self) -> bool {
        matches!(self.audio_codec_for_layout().0.as_str(), "aac" | "libmp3lame")
    }

    /// What the video bitrate means for the picture.
    pub fn video_hint(&self) -> &'static str {
        let bpp = self.video_kbps as f64 * 1000.0 / (self.width as f64 * self.height as f64 * self.source.2).max(1.0);
        match bpp {
            b if b < 0.05 => "Low: small file, blocky in fast motion",
            b if b < 0.1 => "Good for the web and phones",
            b if b < 0.2 => "High: hard to tell from the original",
            _ => "Very high: for masters and further editing",
        }
    }

    pub fn audio_hint(&self) -> &'static str {
        match self.audio_kbps {
            k if k < 128 => "Small: fine for speech",
            k if k < 192 => "Good for music on the web",
            k if k < 320 => "High: hard to tell from the original",
            _ => "Best this format offers",
        }
    }

    /// Audio bitrate in kbit/s as rendered (lossless: estimated).
    fn audio_rate(&self) -> f64 {
        let (codec, _) = self.audio_codec_for_layout();
        let pcm = self.effective_sample_rate() as f64 / 1000.0 * 24.0 * self.audio_layout.channels() as f64;
        match codec.as_str() {
            "pcm_s24le" => pcm,
            "flac" => pcm * 0.6,
            _ => self.audio_kbps as f64,
        }
    }

    /// "About 312 MB for 2:34", from the bitrates and the timeline length.
    pub fn size_estimate(&self) -> String {
        let video = if self.audio_only {
            0.0
        } else if self.video_codec == "prores_ks" {
            // ProRes 422: about 1.4 bits per pixel and frame.
            self.width as f64 * self.height as f64 * self.source.2 * 1.4 / 1000.0
        } else {
            self.video_kbps as f64
        };
        let bytes = (video + self.audio_rate()) * 1000.0 / 8.0 * self.seconds;
        format!("About {} for {}", size_label(bytes), splice_core::Timecode::duration(self.seconds))
    }

    /// What to say under the audio settings when there is no bitrate: why
    /// the preset's codec was replaced, or that the sound is lossless.
    pub fn lossless_note(&self) -> String {
        let (codec, container) = self.audio_codec_for_layout();
        if codec == self.audio_codec {
            return "Lossless: the sound is kept exactly".into();
        }
        let from = match self.audio_codec.as_str() {
            "libmp3lame" => "MP3",
            "aac" => "AAC",
            "flac" => "FLAC",
            other => other,
        };
        format!("{from} can't hold {}, so this is lossless 24-bit PCM ({})", self.audio_layout.badge(), container.to_uppercase())
    }

    pub fn output_path(&self) -> PathBuf {
        self.folder.join(format!("{}.{}", self.file_name, self.audio_codec_for_layout().1))
    }

    /// Codec and file type as rendered: formats that can't carry the chosen
    /// speaker layout fall back to 24-bit PCM (QuickTime for video, WAV for
    /// sound only), which carries any number of channels.
    pub fn audio_codec_for_layout(&self) -> (String, String) {
        let l = self.audio_layout;
        let classic = splice_core::PRESETS.iter().any(|p| p.1 == l) && !l.has_height();
        let fits = match self.audio_codec.as_str() {
            "aac" => classic,
            "libmp3lame" => l.channels() <= 2,
            "flac" => l.channels() <= 8,
            _ => true,
        };
        match (fits, self.audio_only) {
            (true, _) => (self.audio_codec.clone(), self.container.clone()),
            (false, true) => ("pcm_s24le".into(), "wav".into()),
            (false, false) => ("pcm_s24le".into(), "mov".into()),
        }
    }

    /// "MP4 · H.264 · AAC", "WAV · PCM 24-bit".
    pub fn format_label(&self) -> String {
        let (codec, container) = self.audio_codec_for_layout();
        let audio = match codec.as_str() {
            "pcm_s24le" => "PCM 24-bit",
            "libmp3lame" => "MP3",
            "aac" => "AAC",
            "flac" => "FLAC",
            other => other,
        };
        if self.audio_only {
            format!("{} · {audio}", container.to_uppercase())
        } else {
            format!("{} · {} · {audio}", container.to_uppercase(), super::encoders::effective(&self.video_codec))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splice_core::{FrameRate, Timeline};

    fn settings() -> ExportSettings {
        let p = Project::new("P", Timeline::new("T", FrameRate::FPS_25, 1920, 1080, ChannelLayout::Surround51));
        ExportSettings::for_project(&p)
    }

    #[test]
    fn presets_pick_formats_that_fit() {
        let mut s = settings();
        // H.264 Master at 1080p25: about 13 Mbit/s → the 12 Mbit/s stop.
        assert_eq!(s.video_kbps, 12_000);
        s.apply_preset(5); // MP3: stereo only
        assert!(s.audio_only);
        assert_eq!(s.audio_codec_for_layout(), ("libmp3lame".into(), "mp3".into()));
        s.audio_layout = ChannelLayout::Surround51;
        assert_eq!(s.audio_codec_for_layout().1, "wav");
        s.apply_preset(6); // AAC carries 5.1
        assert_eq!(s.audio_codec_for_layout().1, "m4a");
        assert!(s.has_audio_rate());
        s.apply_preset(7);
        assert!(!s.has_audio_rate());
        assert!(s.lossless_note().starts_with("Lossless"));
        s.apply_preset(5);
        s.audio_layout = ChannelLayout::Surround51;
        assert!(s.lossless_note().starts_with("MP3 can't hold 5.1"), "{}", s.lossless_note());
    }

    #[test]
    fn resolutions_keep_the_aspect() {
        let s = settings();
        assert_eq!(s.resolutions(), vec![(1920, 1080), (1280, 720), (960, 540), (854, 480), (640, 360)]);
        assert_eq!(rate_label(12_000), "12 Mbit/s");
        assert_eq!(rate_label(320), "320 kbit/s");
    }
}
