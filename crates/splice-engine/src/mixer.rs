use crate::engine::Shared;
use crate::motion::Motion;
use splice_core::track::db_to_gain;
use splice_core::{ChannelLayout, ClipId, PanMatrix, SurroundPan, TrackId, TrackKind, SAMPLE_RATE};
use std::collections::HashMap;
use std::sync::Arc;

/// Most channels a source file can have (all FFmpeg speaker positions).
const MAX_CH: usize = 32;

/// Real-time surround mixer: clips → tracks (track layout) → master bus
/// (master layout) → output device (folded down if it has fewer channels).
///
/// Gains and pan coefficients are ramped across each block from the values
/// used in the previous block, so dragging a fader or the surround panner
/// during playback changes the sound smoothly instead of in steps.
pub struct Mixer {
    shared: Arc<Shared>,
    device_rate: f64,
    track_buf: Vec<f32>,
    master_buf: Vec<f32>,
    /// Last applied clip coefficients (bus ch × source ch, gain included).
    clip_coef: HashMap<ClipId, Vec<f32>>,
    target: Vec<f32>,
    track_gain: HashMap<TrackId, f32>,
    master_gain: Option<f32>,
    motion: Motion,
}

impl Mixer {
    pub fn new(shared: Arc<Shared>, device_rate: u32) -> Self {
        Self {
            shared,
            device_rate: device_rate as f64,
            track_buf: Vec::new(),
            master_buf: Vec::new(),
            clip_coef: HashMap::new(),
            target: Vec::new(),
            track_gain: HashMap::new(),
            master_gain: None,
            motion: Motion::default(),
        }
    }

    /// Fills an interleaved device buffer and advances the clock.
    pub fn render(&mut self, out: &mut [f32], dev_ch: usize) {
        out.fill(0.0);
        let frames = out.len() / dev_ch.max(1);
        let ratio = SAMPLE_RATE as f64 / self.device_rate;
        if frames == 0 || !self.motion.plan(&self.shared.clock, frames, ratio) {
            return;
        }
        let tl = self.shared.timeline.load_full();
        let media = self.shared.media.load_full();
        let (lo, hi) = self.motion.span();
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
            let bus = track.bus(tl.master_layout);
            let bc = bus.channels();
            self.track_buf.clear();
            self.track_buf.resize(frames * bc, 0.0);
            let mut peaks = vec![0.0f32; tc];
            let tg = db_to_gain(track.gain_db);
            for clip in tl.clips_on(track.id).filter(|c| c.enabled && !c.audio.muted) {
                // Transitions extend a clip past its cut (crossfade).
                let (r0, r1) = tl.play_range(clip);
                let (ps, pe) = (rate.frame_to_sample(r0) as f64, rate.frame_to_sample(r1) as f64);
                if pe <= lo || ps >= hi {
                    continue;
                }
                let cs = rate.frame_to_sample(clip.start) as f64;
                let xfade = tl.crossfade(clip);
                let animated = clip.anim.is_animated(splice_core::Param::Volume);
                let Some(entry) = media.get(&clip.media) else { continue };
                let Some(buf) = entry.audio.as_ref() else { continue };
                let src_layout = ChannelLayout::from_channels(buf.channels);
                let m = track.clip_matrix(src_layout, bus, &clip.audio.pan, clip.channels);
                let meter = PanMatrix::build(src_layout, track.layout, &SurroundPan::default()).keep_sources(clip.channels);
                let src_off = rate.frame_to_sample(clip.source_in) as f64;
                let gain = db_to_gain(clip.audio.gain_db);
                let nch = buf.channels.min(m.src).min(MAX_CH);
                self.target.clear();
                self.target.extend((0..bc * nch).map(|k| m.get(k / nch, k % nch) * gain));
                let prev = self.clip_coef.entry(clip.id).or_insert_with(|| self.target.clone());
                if prev.len() != self.target.len() {
                    prev.clone_from(&self.target);
                }
                let inv = 1.0 / frames as f32;
                let mut sample = [0.0f32; MAX_CH];
                let passes = [(&self.motion.pos, &self.motion.weight, true), (&self.motion.old_pos, &self.motion.old_weight, false)];
                for (pos, weight, main) in passes {
                    for (i, (&t, &wt)) in pos.iter().zip(weight.iter()).enumerate() {
                        if t < ps || t >= pe || wt <= 0.0 {
                            continue;
                        }
                        let src = (t - cs + src_off).max(0.0);
                        let f = t * frames_per_sample;
                        let mut g = clip.fade_gain(f) * xfade.gain(f) * wt;
                        if animated {
                            g *= db_to_gain(clip.gain_db_at(f - clip.start as f64)) / gain.max(1e-6);
                        }
                        let si = src as usize;
                        let fr = (src - si as f64) as f32;
                        for (sc, v) in sample.iter_mut().enumerate().take(nch) {
                            let a = buf.sample(si, sc);
                            *v = (a + (buf.sample(si + 1, sc) - a) * fr) * g;
                        }
                        let w = if main { (i + 1) as f32 * inv } else { 1.0 };
                        for d in 0..bc {
                            let mut acc = 0.0;
                            for (sc, v) in sample.iter().enumerate().take(nch) {
                                let k = d * nch + sc;
                                acc += v * (prev[k] + (self.target[k] - prev[k]) * w);
                            }
                            self.track_buf[i * bc + d] += acc;
                        }
                        if main {
                            for (d, pk) in peaks.iter_mut().enumerate() {
                                let mut acc = 0.0;
                                for (sc, v) in sample.iter().enumerate().take(nch) {
                                    acc += v * meter.get(d, sc);
                                }
                                *pk = pk.max((acc * gain * tg).abs());
                            }
                        }
                    }
                }
                prev.clone_from(&self.target);
            }
        let tm = PanMatrix::build(bus, tl.master_layout, &SurroundPan::default());
            let tg0 = *self.track_gain.entry(track.id).or_insert(tg);
            self.track_gain.insert(track.id, tg);
            for i in 0..frames {
                let g = tg0 + (tg - tg0) * (i + 1) as f32 / frames as f32;
                for s in 0..bc {
                    let v = self.track_buf[i * bc + s] * g;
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
        let mg0 = self.master_gain.replace(mg).unwrap_or(mg);
        let mut master_peaks = vec![0.0f32; mc];
        for (i, v) in self.master_buf.iter_mut().enumerate() {
            *v *= mg0 + (mg - mg0) * (i / mc + 1) as f32 / frames as f32;
            master_peaks[i % mc] = master_peaks[i % mc].max(v.abs());
        }
        self.shared.meters.publish(&track_peaks, &master_peaks);
        // Forget clips that are gone so the map does not grow forever.
        if self.clip_coef.len() > 256 {
            self.clip_coef.retain(|id, _| tl.clip(*id).is_some());
        }
        route_to_device(&self.master_buf, tl.master_layout, out, dev_ch);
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
