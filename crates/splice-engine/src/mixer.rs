use crate::engine::Shared;
use splice_core::track::db_to_gain;
use splice_core::{ChannelLayout, PanMatrix, SurroundPan, TrackKind, SAMPLE_RATE};
use std::sync::Arc;

/// Real-time surround mixer: clips → tracks (track layout) → master bus
/// (master layout) → output device (folded down if it has fewer channels).
pub struct Mixer {
    shared: Arc<Shared>,
    device_rate: f64,
    track_buf: Vec<f32>,
    master_buf: Vec<f32>,
}

impl Mixer {
    pub fn new(shared: Arc<Shared>, device_rate: u32) -> Self {
        Self { shared, device_rate: device_rate as f64, track_buf: Vec::new(), master_buf: Vec::new() }
    }

    /// Fills an interleaved device buffer and advances the clock.
    pub fn render(&mut self, out: &mut [f32], dev_ch: usize) {
        out.fill(0.0);
        let frames = out.len() / dev_ch.max(1);
        let clock = &self.shared.clock;
        if !clock.is_playing() || frames == 0 {
            return;
        }
        let tl = self.shared.timeline.load_full();
        let media = self.shared.media.load_full();
        let ratio = SAMPLE_RATE as f64 / self.device_rate;
        let step = ratio * clock.speed() as f64;
        let pos0 = clock.position();
        let (lo, hi) = (pos0.min(pos0 + step * frames as f64), pos0.max(pos0 + step * frames as f64));
        let mc = tl.master_layout.channels();
        self.master_buf.clear();
        self.master_buf.resize(frames * mc, 0.0);
        let rate = tl.rate;
        let frames_per_sample = rate.as_f64() / SAMPLE_RATE as f64;
        let solo = tl.any_solo();
        let mut track_peaks = Vec::new();
        for track in tl.tracks_of(TrackKind::Audio) {
            let tc = track.layout.channels();
            if track.muted || (solo && !track.solo) {
                track_peaks.push((track.id, vec![0.0; tc]));
                continue;
            }
            // Surround tracks keep their own bus; mono/stereo tracks pan straight
            // into the master so clip surround positions are preserved.
            let bus = if track.layout.is_surround() { track.layout } else { tl.master_layout };
            let bc = bus.channels();
            self.track_buf.clear();
            self.track_buf.resize(frames * bc, 0.0);
            let mut peaks = vec![0.0f32; tc];
            let tg = db_to_gain(track.gain_db);
            for clip in tl.clips_on(track.id).filter(|c| c.enabled && !c.audio.muted) {
                let cs = rate.frame_to_sample(clip.start) as f64;
                let ce = rate.frame_to_sample(clip.end()) as f64;
                if ce <= lo || cs >= hi {
                    continue;
                }
                let Some(entry) = media.get(&clip.media) else { continue };
                let Some(buf) = entry.audio.as_ref() else { continue };
                let src_layout = ChannelLayout::from_channels(buf.channels);
                let m = PanMatrix::build(src_layout, bus, &clip.audio.pan);
                let meter = PanMatrix::build(src_layout, track.layout, &SurroundPan::default());
                let src_off = rate.frame_to_sample(clip.source_in) as f64;
                let gain = db_to_gain(clip.audio.gain_db);
                let nch = buf.channels.min(m.src);
                let mut sample = [0.0f32; 8];
                for i in 0..frames {
                    let t = pos0 + step * i as f64;
                    if t < cs || t >= ce {
                        continue;
                    }
                    let src = t - cs + src_off;
                    let g = gain * clip.fade_gain(t * frames_per_sample);
                    let si = src as usize;
                    let fr = (src - si as f64) as f32;
                    for (sc, v) in sample.iter_mut().enumerate().take(nch) {
                        let a = buf.sample(si, sc);
                        *v = (a + (buf.sample(si + 1, sc) - a) * fr) * g;
                    }
                    for d in 0..bc {
                        let mut acc = 0.0;
                        for (sc, v) in sample.iter().enumerate().take(nch) {
                            acc += v * m.get(d, sc);
                        }
                        self.track_buf[i * bc + d] += acc;
                    }
                    for (d, pk) in peaks.iter_mut().enumerate() {
                        let mut acc = 0.0;
                        for (sc, v) in sample.iter().enumerate().take(nch) {
                            acc += v * meter.get(d, sc);
                        }
                        *pk = pk.max((acc * tg).abs());
                    }
                }
            }
            let tm = PanMatrix::build(bus, tl.master_layout, &SurroundPan::default());
            for i in 0..frames {
                for s in 0..bc {
                    let v = self.track_buf[i * bc + s] * tg;
                    if v == 0.0 {
                        continue;
                    }
                    for d in 0..mc {
                        self.master_buf[i * mc + d] += v * tm.get(d, s);
                    }
                }
            }
            track_peaks.push((track.id, peaks));
        }
        let mg = db_to_gain(tl.master_gain_db);
        let mut master_peaks = vec![0.0f32; mc];
        for (i, v) in self.master_buf.iter_mut().enumerate() {
            *v *= mg;
            master_peaks[i % mc] = master_peaks[i % mc].max(v.abs());
        }
        self.shared.meters.publish(&track_peaks, &master_peaks);
        route_to_device(&self.master_buf, tl.master_layout, out, dev_ch);
        clock.advance(ratio * frames as f64);
    }
}

fn route_to_device(master: &[f32], layout: ChannelLayout, out: &mut [f32], dev_ch: usize) {
    let mc = layout.channels();
    let frames = out.len() / dev_ch;
    if mc == 1 {
        for i in 0..frames {
            out[i * dev_ch..(i + 1) * dev_ch].fill(master[i]);
        }
    } else if dev_ch >= mc {
        for i in 0..frames {
            out[i * dev_ch..i * dev_ch + mc].copy_from_slice(&master[i * mc..(i + 1) * mc]);
        }
    } else {
        let dl = ChannelLayout::from_channels(dev_ch);
        let m = PanMatrix::build(layout, dl, &SurroundPan::default());
        for i in 0..frames {
            for d in 0..dl.channels().min(dev_ch) {
                out[i * dev_ch + d] = (0..mc).map(|s| master[i * mc + s] * m.get(d, s)).sum();
            }
        }
    }
    out.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.0));
}
