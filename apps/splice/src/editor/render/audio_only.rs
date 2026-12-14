//! Sound-only render: FFmpeg mixes the timeline's audio (the same filter
//! graph as a video render) straight into an audio file. No picture is drawn.

use super::super::export::{audio_args, audio_graph, ExportSettings};
use splice_core::Project;
use std::io::{BufRead, BufReader, Read};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub fn run(ffmpeg: &std::path::Path, project: &Project, s: &ExportSettings, state: &Mutex<(f32, String)>, cancel: &AtomicBool) -> Result<(), String> {
    let tl = &project.timeline;
    let total = tl.rate.frame_to_secs(tl.duration()).max(0.001);
    let (inputs, graph) = audio_graph(project, s, 0)?;
    let mut args: Vec<String> = ["-hide_banner", "-y", "-nostdin", "-loglevel", "error", "-progress", "pipe:1", "-nostats"].map(String::from).to_vec();
    args.extend(inputs);
    args.extend(["-filter_complex".into(), graph, "-map".into(), "[aout]".into(), "-vn".into()]);
    args.extend(audio_args(s));
    args.extend(["-ar".into(), "48000".into(), s.output_path().to_string_lossy().to_string()]);
    let mut child = std::process::Command::new(ffmpeg).args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Failed: {e}"))?;
    let stdout = child.stdout.take().ok_or("no progress output")?;
    let mut stderr = child.stderr.take().ok_or("no encoder log")?;
    let log = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    // `-progress` writes key=value lines; out_time_us is how far it got.
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(s.output_path());
            return Err("Render cancelled".into());
        }
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<f64>().ok()) {
            let p = (us / 1e6 / total).clamp(0.0, 1.0) as f32;
            *state.lock().unwrap() = (p, format!("Mixing sound… {:.0} %", p * 100.0));
        }
    }
    let ok = child.wait().map(|st| st.success()).unwrap_or(false);
    let text = log.join().unwrap_or_default();
    if ok {
        Ok(())
    } else {
        Err(format!("Render failed: {}", text.lines().last().unwrap_or("the encoder stopped")))
    }
}
