use crate::{MediaError, Result};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// Finds a tool: first next to the executable (`bin/`, that is where the
/// installer puts the bundled FFmpeg), then on `PATH`.
fn locate(tool: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) { format!("{tool}.exe") } else { tool.to_string() };
    if let Ok(me) = std::env::current_exe() {
        if let Some(dir) = me.parent() {
            for cand in [dir.join("bin").join(&exe), dir.join(&exe)] {
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|p| p.join(&exe)).find(|p| p.is_file())
}

pub fn ffmpeg_path() -> Option<&'static PathBuf> {
    static P: OnceLock<Option<PathBuf>> = OnceLock::new();
    P.get_or_init(|| locate("ffmpeg")).as_ref()
}

pub fn ffprobe_path() -> Option<&'static PathBuf> {
    static P: OnceLock<Option<PathBuf>> = OnceLock::new();
    P.get_or_init(|| locate("ffprobe")).as_ref()
}

/// `ffmpeg` command with quiet logging and stdout piped.
pub fn ffmpeg() -> Result<Command> {
    let mut c = Command::new(ffmpeg_path().ok_or(MediaError::FfmpegMissing)?);
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    c.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null());
    hide_console(&mut c);
    Ok(c)
}

pub fn ffprobe() -> Result<Command> {
    let mut c = Command::new(ffprobe_path().ok_or(MediaError::FfmpegMissing)?);
    c.args(["-hide_banner", "-loglevel", "error"]);
    c.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    hide_console(&mut c);
    Ok(c)
}

/// Version string of the FFmpeg backend, for the splash screen / about box.
pub fn version() -> Option<String> {
    let out = ffmpeg().ok()?.arg("-version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace().nth(2).map(str::to_string)
}

#[cfg(windows)]
fn hide_console(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
fn hide_console(_: &mut Command) {}

/// Names of the encoders the installed FFmpeg offers (`ffmpeg -encoders`),
/// read once.
pub fn encoders() -> &'static std::collections::HashSet<String> {
    static E: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    E.get_or_init(|| {
        let Some(out) = ffmpeg().ok().and_then(|mut c| c.args(["-hide_banner", "-encoders"]).output().ok()) else {
            return Default::default();
        };
        // Lines look like " V....D libx264    libx264 H.264 / AVC ..."
        String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.split_whitespace().nth(1).map(str::to_string)).collect()
    })
}
