//! Export settings, presets and the FFmpeg side of a render: the surround
//! mix as one filter graph and the encoder arguments. The picture itself is
//! drawn in Rust (see `render`).

use splice_core::track::db_to_gain;
use splice_core::{ChannelLayout, Ease, MediaId, PanMatrix, Param, Project, SurroundPan, Timeline, TrackKind};
use std::collections::HashMap;
use std::fmt::Write as _;

pub use super::export_settings::{ExportSettings, PRESETS};

fn ff_layout(l: ChannelLayout) -> String {
    l.ff_name()
}

fn pan_expr(out: ChannelLayout, m: &[Vec<f32>]) -> String {
    let mut s = format!("pan={}", ff_layout(out));
    for (d, row) in m.iter().enumerate() {
        let terms: Vec<String> = row.iter().enumerate().filter(|(_, g)| g.abs() > 1e-5).map(|(i, g)| format!("{g:.5}*c{i}")).collect();
        let _ = write!(s, "|c{d}={}", if terms.is_empty() { "0*c0".to_string() } else { terms.join("+") });
    }
    s
}

/// FFmpeg inputs and filter graph for the surround mix (`[aout]`). Input
/// numbers start at `first_input` (the rendered picture is input 0).
pub fn audio_graph(project: &Project, s: &ExportSettings, first_input: usize) -> Result<(Vec<String>, String), String> {
    let tl: &Timeline = &project.timeline;
    let dur = tl.rate.frame_to_secs(tl.duration());
    if dur <= 0.0 {
        return Err("The timeline is empty".into());
    }
    let fps = tl.rate.as_f64();
    let secs = |f: i64| tl.rate.frame_to_secs(f);
    let mut inputs: Vec<String> = Vec::new();
    let mut index: HashMap<MediaId, usize> = HashMap::new();
    let mut input_of = |m: MediaId, inputs: &mut Vec<String>| -> Option<usize> {
        if let Some(i) = index.get(&m) {
            return Some(*i);
        }
        let info = project.media(m)?;
        inputs.extend(["-i".into(), info.path.to_string_lossy().to_string()]);
        let i = first_input + index.len();
        index.insert(m, i);
        Some(i)
    };
    let mut g = String::new();
    // ---- audio ----
    let master = tl.master_layout;
    let solo = tl.any_solo();
    let mut streams = Vec::new();
    for track in tl.tracks_of(TrackKind::Audio).filter(|t| !t.muted && (!solo || t.solo)) {
        let bus = track.bus(master);
        let tm = PanMatrix::build(bus, master, &SurroundPan::default());
        for c in tl.clips_on(track.id).filter(|c| c.enabled && !c.audio.muted) {
            let Some(info) = project.media(c.media).filter(|m| m.has_audio()) else { continue };
            let Some(i) = input_of(c.media, &mut inputs) else { continue };
            let src_layout = info.audio_layout();
            let cm = track.clip_matrix(src_layout, bus, &c.audio.pan, c.channels);
            let gain = if c.anim.is_animated(Param::Volume) { 1.0 } else { db_to_gain(c.audio.gain_db) } * db_to_gain(track.gain_db);
            let m: Vec<Vec<f32>> = (0..master.channels())
                .map(|d| (0..src_layout.channels()).map(|sc| (0..bus.channels()).map(|b| tm.get(d, b) * cm.get(b, sc)).sum::<f32>() * gain).collect())
                .collect();
            // Transitions extend the clip past its cut and crossfade it.
            let (r0, r1) = tl.play_range(c);
            let src0 = c.source_frame(r0);
            let pad = (-src0).max(0);
            let (start, len) = (secs(r0), secs(r1 - r0));
            let n = streams.len();
            let _ = write!(
                g,
                "[{i}:a]atrim=start={:.4}:duration={:.4},asetpts=PTS-STARTPTS,aresample=48000,aformat=channel_layouts={},{}",
                secs(src0.max(0)),
                secs(r1 - r0 - pad),
                ff_layout(src_layout),
                pan_expr(master, &m)
            );
            if pad > 0 {
                let _ = write!(g, ",adelay={}:all=1", (secs(pad) * 1000.0).round() as i64);
            }
            let head = secs(c.start - r0);
            if c.fade_in > 0 {
                let _ = write!(g, ",afade=t=in:st={head:.4}:d={:.4}:curve={}", secs(c.fade_in), afade_curve(c.fade_in_ease));
            }
            if c.fade_out > 0 {
                let _ = write!(g, ",afade=t=out:st={:.4}:d={:.4}:curve={}", head + secs(c.duration - c.fade_out), secs(c.fade_out), afade_curve(c.fade_out_ease));
            }
            let xf = tl.crossfade(c);
            if let Some((w0, d)) = xf.fade_in {
                let _ = write!(g, ",afade=t=in:st={:.4}:d={:.4}:curve=qsin", (w0 - r0 as f64) / fps, d / fps);
            }
            if let Some((w0, d)) = xf.fade_out {
                let _ = write!(g, ",afade=t=out:st={:.4}:d={:.4}:curve=qsin", (w0 - r0 as f64) / fps, d / fps);
            }
            if let Some(expr) = volume_expr(c, r0, fps) {
                let _ = write!(g, ",volume='{expr}':eval=frame");
            }
            let _ = write!(g, ",apad,atrim=0:{len:.4},adelay={}:all=1[a{n}];", (start * 1000.0).round() as i64);
            streams.push(format!("[a{n}]"));
        }
    }
    let out_layout = s.audio_layout;
    let fold = PanMatrix::build(master, out_layout, &SurroundPan::default());
    let fold_m: Vec<Vec<f32>> = (0..out_layout.channels()).map(|d| (0..master.channels()).map(|sc| fold.get(d, sc)).collect()).collect();
    let mg = db_to_gain(tl.master_gain_db);
    if streams.is_empty() {
        let _ = write!(g, "anullsrc=r=48000:cl={}:d={dur:.4}[aout]", ff_layout(out_layout));
    } else {
        let _ = write!(
            g,
            "{}amix=inputs={}:normalize=0:duration=longest,volume={mg:.5},{},apad,atrim=0:{dur:.4}[aout]",
            streams.join(""),
            streams.len(),
            pan_expr(out_layout, &fold_m)
        );
    }
    Ok((inputs, g))
}

/// Encoder settings and output file.
pub fn encoder_args(s: &ExportSettings, fps: f64, frames: i64) -> Vec<String> {
    let mut args = Vec::new();
    let encoder = super::encoders::effective(&s.video_codec);
    args.extend(["-r".into(), format!("{fps}"), "-c:v".into(), encoder.clone()]);
    match encoder.as_str() {
        "prores_ks" => args.extend(["-profile:v", "2", "-pix_fmt", "yuv422p10le"].map(String::from)),
        e => args.extend(super::encoders::bitrate_args(e, s.video_kbps)),
    }
    args.extend(audio_args(s));
    if s.audio_codec_for_layout().1 == "mp4" {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }
    args.extend(["-frames:v".into(), frames.to_string(), s.output_path().to_string_lossy().to_string()]);
    args
}

/// Audio codec and bitrate.
pub fn audio_args(s: &ExportSettings) -> Vec<String> {
    let (codec, _) = s.audio_codec_for_layout();
    let mut args = vec!["-c:a".to_string(), codec.clone(), "-ar".into(), s.effective_sample_rate().to_string()];
    if s.has_audio_rate() {
        args.extend(["-b:a".into(), format!("{}k", s.audio_kbps)]);
    }
    args
}

/// Closest FFmpeg fade curve for an easing curve.
fn afade_curve(e: Ease) -> &'static str {
    match e {
        Ease::Linear => "tri",
        Ease::In => "cub",
        Ease::Out => "par",
        _ => "hsin",
    }
}

/// Volume keyframes as a per-frame FFmpeg expression (t = 0 at `r0`).
/// The curve is sampled, so eased segments match the preview closely.
fn volume_expr(c: &splice_core::Clip, r0: i64, fps: f64) -> Option<String> {
    let keys = c.anim.keys(Param::Volume);
    let (first, last) = (keys.first()?, keys.last()?);
    let off = (c.start - r0) as f64;
    let at = |local: f64| db_to_gain(c.gain_db_at(local));
    let t = |local: f64| (local + off) / fps;
    let mut terms = vec![format!("lt(t,{:.4})*{:.5}", t(first.frame as f64), at(first.frame as f64))];
    let span = (last.frame - first.frame).max(1) as f64;
    let n = ((span / 2.0).ceil() as usize).clamp(1, 240);
    for k in 0..n {
        let (l0, l1) = (first.frame as f64 + span * k as f64 / n as f64, first.frame as f64 + span * (k + 1) as f64 / n as f64);
        let (v0, v1) = (at(l0), at(l1));
        terms.push(format!("gte(t,{:.4})*lt(t,{:.4})*({v0:.5}+{:.5}*(t-{:.4}))", t(l0), t(l1), (v1 - v0) / (t(l1) - t(l0)) as f32, t(l0)));
    }
    terms.push(format!("gte(t,{:.4})*{:.5}", t(last.frame as f64), at(last.frame as f64)));
    Some(terms.join("+"))
}
