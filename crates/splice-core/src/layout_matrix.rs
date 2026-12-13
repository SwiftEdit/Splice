//! Routing matrices: how a source layout lands in a destination layout.
//! Works for any speaker combination, including height speakers and subs.

use crate::layout::{ChannelLayout, SurroundPan};

/// Gains `[dst][src]`, flattened row-major (`dst * src_channels + src`).
#[derive(Clone, Debug, PartialEq)]
pub struct PanMatrix {
    pub src: usize,
    pub dst: usize,
    pub gains: Vec<f32>,
}

impl PanMatrix {
    pub fn zero(src: usize, dst: usize) -> Self {
        Self { src, dst, gains: vec![0.0; src * dst] }
    }

    pub fn get(&self, dst: usize, src: usize) -> f32 {
        self.gains[dst * self.src + src]
    }

    /// Silences every source channel not in `channels` (bit i = channel i).
    pub fn keep_sources(mut self, channels: Option<u32>) -> Self {
        let Some(mask) = channels else { return self };
        for s in (0..self.src.min(32)).filter(|s| mask & (1 << s) == 0) {
            for d in 0..self.dst {
                self.gains[d * self.src + s] = 0.0;
            }
        }
        self
    }

    fn add(&mut self, dst: usize, src: usize, g: f32) {
        self.gains[dst * self.src + src] += g;
    }

    /// Builds the matrix routing `src` into `dst` with the given pan.
    pub fn build(src: ChannelLayout, dst: ChannelLayout, pan: &SurroundPan) -> Self {
        let (sc, dc) = (src.channels(), dst.channels());
        let mut m = Self::zero(sc, dc);
        if src.is_surround() || (src == dst && pan.is_default()) {
            return Self::remap(src, dst);
        }
        let speakers = dst.speaker_positions_3d();
        let lfes = dst.lfe_indices();
        let direct = pan.is_default() && src == ChannelLayout::Stereo && dst.channels() >= 2;
        let front = [index_of(dst, "FL"), index_of(dst, "FR")];
        for s in 0..sc {
            let offset = if sc == 1 { 0.0 } else { (s as f32 - 0.5) * pan.width };
            let pos = [(pan.x + offset).clamp(-1.0, 1.0), pan.y, pan.z];
            match front[s.min(1)] {
                Some(d) if direct => m.add(d, s, 1.0),
                _ => point_gains(pos, &speakers).iter().enumerate().for_each(|(d, g)| m.add(d, s, *g)),
            }
            for &l in &lfes {
                m.add(l, s, pan.lfe / (sc * lfes.len()) as f32);
            }
        }
        m
    }

    /// Speaker-by-speaker mapping: identical speakers pass 1:1, missing ones
    /// are placed by position (fold-down / up-mix), subs go to subs.
    fn remap(src: ChannelLayout, dst: ChannelLayout) -> Self {
        let mut m = Self::zero(src.channels(), dst.channels());
        let dst_sp = dst.speakers();
        let dst_pos = dst.speaker_positions_3d();
        let dst_lfe = dst.lfe_indices();
        let mono = dst.channels() == 1;
        for (s, (sp, pos)) in src.speakers().iter().zip(src.speaker_positions_3d()).enumerate() {
            if let Some(d) = dst_sp.iter().position(|x| x == sp) {
                m.add(d, s, 1.0);
            } else if sp.is_lfe() {
                // LFE2 → LFE when the destination has a single sub; dropped without subs.
                dst_lfe.iter().for_each(|&d| m.add(d, s, 1.0 / dst_lfe.len() as f32));
            } else if let Some(p) = pos {
                let g = if mono { 0.5 } else { 1.0 };
                point_gains(p, &dst_pos).iter().enumerate().for_each(|(d, v)| m.add(d, s, v * g));
            }
        }
        m
    }
}

fn index_of(l: ChannelLayout, ff: &str) -> Option<usize> {
    l.speakers().iter().position(|s| s.ff == ff)
}

/// Distance-based amplitude panning (3D) with constant power.
fn point_gains(pos: [f32; 3], speakers: &[Option<[f32; 3]>]) -> Vec<f32> {
    let raw: Vec<f32> = speakers
        .iter()
        .map(|sp| match sp {
            Some(p) => {
                let d = ((pos[0] - p[0]).powi(2) + (pos[1] - p[1]).powi(2) + (pos[2] - p[2]).powi(2)).sqrt();
                1.0 / (d + 0.06).powi(3)
            }
            None => 0.0,
        })
        .collect();
    let norm = raw.iter().map(|g| g * g).sum::<f32>().sqrt().max(1e-9);
    raw.iter().map(|g| g / norm).collect()
}

#[cfg(test)]
#[path = "layout_matrix_tests.rs"]
mod tests;
