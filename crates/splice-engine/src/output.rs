use crate::engine::Shared;
use crate::mixer::Mixer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use splice_core::SAMPLE_RATE;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct AudioStatus {
    pub device: String,
    pub channels: usize,
    pub rate: u32,
    /// No sound card: the clock runs from a timer and the mix is discarded.
    pub null_device: bool,
}

/// Keeps the audio stream (or the fallback timer thread) alive.
pub struct AudioOutput {
    _stream: Option<cpal::Stream>,
    pub status: AudioStatus,
}

impl AudioOutput {
    pub fn start(shared: Arc<Shared>) -> Self {
        // Screenshot runs (`SPLICE_AUTOPILOT`) and `SPLICE_NO_AUDIO` play
        // silently: the timer clock drives playback, nothing is heard.
        if std::env::var_os("SPLICE_AUTOPILOT").is_some() || std::env::var_os("SPLICE_NO_AUDIO").is_some() {
            spawn_null(shared);
            let status = AudioStatus { device: "No output (silent run)".into(), channels: 2, rate: SAMPLE_RATE, null_device: true };
            return Self { _stream: None, status };
        }
        match open_device(shared.clone()) {
            Ok((stream, status)) => Self { _stream: Some(stream), status },
            Err(e) => {
                log::warn!("no audio device ({e}); using timer clock");
                spawn_null(shared);
                let status = AudioStatus { device: "No output (timer clock)".into(), channels: 2, rate: SAMPLE_RATE, null_device: true };
                Self { _stream: None, status }
            }
        }
    }
}

fn open_device(shared: Arc<Shared>) -> Result<(cpal::Stream, AudioStatus), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no default output device")?;
    let name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Audio device".into());
    let def = device.default_output_config().map_err(|e| e.to_string())?;
    let channels = def.channels() as usize;
    let mut last_err = String::new();
    for rate in [SAMPLE_RATE, def.sample_rate()] {
        let config = cpal::StreamConfig { channels: def.channels(), sample_rate: rate, buffer_size: cpal::BufferSize::Default };
        let mut mixer = Mixer::new(shared.clone(), rate);
        let built = match def.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| mixer.render(data, channels),
                |e| log::error!("audio stream error: {e}"),
                None,
            ),
            cpal::SampleFormat::I16 => {
                let mut scratch = Vec::new();
                device.build_output_stream(
                    config,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        scratch.resize(data.len(), 0.0);
                        mixer.render(&mut scratch, channels);
                        data.iter_mut().zip(&scratch).for_each(|(d, s)| *d = (s * i16::MAX as f32) as i16);
                    },
                    |e| log::error!("audio stream error: {e}"),
                    None,
                )
            }
            other => return Err(format!("unsupported sample format {other:?}")),
        };
        match built {
            Ok(stream) => {
                stream.play().map_err(|e| e.to_string())?;
                return Ok((stream, AudioStatus { device: name, channels, rate, null_device: false }));
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(last_err)
}

/// Fallback when no device exists: renders the mix in real time anyway so
/// the clock and the meters behave exactly as with a sound card.
fn spawn_null(shared: Arc<Shared>) {
    std::thread::Builder::new()
        .name("splice-null-audio".into())
        .spawn(move || {
            let mut mixer = Mixer::new(shared.clone(), SAMPLE_RATE);
            let mut last = Instant::now();
            let mut buf = Vec::new();
            while !shared.is_shutdown() {
                std::thread::sleep(Duration::from_millis(10));
                let now = Instant::now();
                let frames = ((now - last).as_secs_f64() * SAMPLE_RATE as f64) as usize;
                if frames == 0 {
                    continue;
                }
                last = now;
                buf.resize(frames * 2, 0.0);
                mixer.render(&mut buf, 2);
            }
        })
        .expect("spawn null audio");
}
