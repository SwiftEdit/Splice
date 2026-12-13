<div align="center">

<img src="assets/brand/splice-256.png" width="112" alt="Splice logo">

# Splice

**Video editor by SwiftEdit, written entirely in Rust**

</div>

**Download** (built automatically from `main`):
[Windows (Splice-Setup.exe)](https://github.com/SwiftEdit/Splice/releases/latest/download/Splice-Setup.exe) ·
[macOS Apple silicon (.dmg)](https://github.com/SwiftEdit/Splice/releases/latest/download/Splice-macOS-arm64.dmg) ·
[macOS Intel (.dmg)](https://github.com/SwiftEdit/Splice/releases/latest/download/Splice-macOS-intel.dmg)

On Windows, running a newer setup updates an installed Splice. On macOS, drag
Splice into Applications; the app is not notarised, so the first launch needs
System Settings > Privacy & Security > Open Anyway.

![Splice editor](docs/screenshots/04-editor.png)

## Features

- **Playback without interruptions while editing:** the timeline is an
  immutable snapshot (`Arc<Timeline>` + `ArcSwap`); frames are cached by
  *(media, source frame)*, so cutting, moving or trimming never empties the
  cache. Decoder threads prepare the frames ahead of the playhead, the audio
  clock drives the picture, and the viewer never waits for a frame.
- **Layout inspired by professional editors:** Media Pool, source and
  program viewer, Inspector, Effects Library, multi-track timeline, mixer,
  pages *Media · Edit · Audio · Deliver*.
- **Surround & immersive audio:** Mono, Stereo, 2.1, LCR, Quad, 5.0, 5.1,
  6.1, 7.1, 5.1.2, 5.1.4, 7.1.2, 7.1.4, 9.1.6 and **your own speaker layouts**:
  ear level, height speakers (top) and up to two subwoofers, saved as your own
  presets. 3D panner with height and LFE send, per-channel meters, multichannel
  files automatically get a matching track. Fader and panner moves are
  smoothed, so dragging them during playback does not click.
- **One audio track per speaker:** a new surround project (or *Add Track >
  One Track per Speaker*) creates a mono track for every speaker of the
  layout, e.g. 8 tracks for 7.1. Files are split by channel onto these tracks
  (stereo on L and R, mono on C, 5.1 on its six speakers; channels the layout
  lacks fold onto the nearest speaker). The parts stay linked. Changing the
  master format adds the tracks for new speakers.
- **Transitions:** 90 transitions between clips in eight groups (Dissolves,
  Wipes, Slides, Shapes, Zoom & Spin, Blur & Light, Glitch & Distort, 3D),
  for example Blur Dissolve, Film Burn, Light Leak, Glitch, Pixelate, Cube,
  Flip, Door, Heart and Star. Each has an animated preview in the Effects
  Library. Drop one on a cut and set its length and curve in the Inspector;
  the preview and the render show the same picture.
- **Filters:** 37 colour looks in five groups (Natural, Cinematic, Vintage,
  Black & White, Creative) with a strength slider, plus colour correction:
  exposure, contrast, saturation, vibrance, temperature, tint, highlights,
  shadows, fade and hue.
- **Video effects:** 46 effects in six groups: Blur (gaussian, directional,
  zoom, spin, tilt-shift, glow ...), Color, Stylize (vignette, film grain,
  sketch, halftone, mosaic, cinema bars, crop ...), Distort (mirror,
  kaleidoscope, wave, swirl, lens, camera shake, RGB split ...), Retro &
  Glitch (glitch, VHS, old film, CRT, light leak ...) and Keying (chroma key,
  luma key). Effects stack per clip; each can be switched off, reordered and
  adjusted. They run in Rust on background threads, so the viewer never
  waits for them, and the render uses the same code.
- **Keyframes and easing curves:** Zoom, position, rotation, opacity and
  volume can be animated with keyframes. Every keyframe, fade and transition
  has a curve: Linear, Ease In, Ease Out, Smooth, Strong, Overshoot, Bounce,
  Elastic or your own curve with two handles. 15 ready-made animations
  (Fade In, Pop In, Slide In, Drop In, Slow Zoom ...).
- **Smooth scrubbing:** dragging the playhead plays the sound like a tape,
  without stutter, also while playback is running.
- **Settings:** a sidebar with General, Interface, Timeline, Viewer,
  Playback, Audio and Keyboard: interface scale, track heights, autosave,
  cache size, lookahead, scrub audio and more.
- **Viewer snapping:** pictures snap to the centre lines and frame edges
  while you move them (Settings > Viewer, hold Alt to move freely).
- **Save Project with Media:** copies every video and audio file into the
  project folder, so the whole project opens on another computer.
- **New project dialog:** format (16:9, 9:16, 1:1, 4:5, 4:3, 17:9, 21:9),
  resolution up to 8K or custom, 23.976 to 120 fps, master bus, starting tracks.
- **Render:** H.264, H.265, ProRes 422, YouTube; immersive layouts are
  rendered as multichannel PCM in MOV (e.g. 12 channels for 7.1.4).
- **Own window design:** borderless windows with Splice's own title bar
  (File and Edit menus in the editor), fixed-size start window.
- **Custom start screen and installer:** splash screen, project overview and
  a single-file setup with its own window design, components, shortcuts,
  `.splice` file association and an uninstaller.

## Screenshots

| | |
|---|---|
| ![Splash](docs/screenshots/01-splash.png) | ![Start](docs/screenshots/02-start.png) |
| ![New project](docs/screenshots/03-new-project.png) | ![Surround panner](docs/screenshots/05-surround-panner.png) |
| ![Audio](docs/screenshots/06-audio-page.png) | ![Speaker layout](docs/screenshots/08-speaker-layout.png) |
| ![Deliver](docs/screenshots/07-deliver.png) | ![Media page](docs/screenshots/10-media-page.png) |
| ![Transitions](docs/screenshots/11-transitions.png) | ![Keyframes](docs/screenshots/12-keyframes.png) |
| ![Filters](docs/screenshots/13-effects.png) | ![Video effects](docs/screenshots/14-video-effects.png) |
| ![Settings](docs/screenshots/09-settings.png) | ![Setup](docs/screenshots/setup-1-welcome.png) |

More in [`docs/screenshots`](docs/screenshots).

## Build

Requirements: a current stable Rust and FFmpeg (`ffmpeg` + `ffprobe`), either
on the `PATH`, next to `splice(.exe)` or in its `bin/` folder.

```bash
cargo run --release -p splice
```

```bash
cargo test --workspace
```

Linux additionally needs the usual X11/Wayland and ALSA development packages
(`libasound2-dev`, `libxkbcommon-dev`, …).

### Building the installer

```bash
FFMPEG_BIN_DIR=/path/to/ffmpeg/bin scripts/package.sh
```

macOS (Splice.app in a DMG; `<ffmpeg-dir>` holds `ffmpeg` and `ffprobe`):

```bash
scripts/package-macos.sh aarch64-apple-darwin <ffmpeg-dir> arm64
```

`package.sh` produces `dist/Splice-Setup-<version>-<os>[.exe]`: the setup program with
the payload (Splice, licenses, optional FFmpeg) appended to it.
On Windows, run the script in Git Bash and pass the `bin` folder of an LGPL
"shared" FFmpeg build. The Windows executables embed the icon from
`assets/brand/splice.ico`.

## Architecture

| Crate | Purpose |
|---|---|
| `crates/splice-core` | Data model: timeline, clips, edits, undo, speaker layouts, routing matrices |
| `crates/splice-media` | FFmpeg as a separate process: probe, video/audio decoding, waveforms, thumbnails |
| `crates/splice-engine` | Playback: frame cache, look-ahead decoders, surround mixer, audio output (cpal) |
| `crates/splice-fx` | Video effects, colour and looks on the CPU (shared by viewer and render) |
| `crates/splice-ui` | Theme, fonts, icons, logo (shared by the app and the installer) |
| `apps/splice` | The editor (egui/eframe) |
| `apps/splice-installer` | `splice-setup` (installer) and `splice-pack` (packaging) |

Demo media: `scripts/make-demo-media.sh <dir>` generates synthetic clips
(including 5.1 and 7.1.4 audio). Start the app with `SPLICE_DEMO_MEDIA=<dir>` to
get the "Splice Demo" project on the start screen.

## Licenses

Fonts: Instrument Sans and Red Hat Mono (SIL OFL 1.1), icons: Tabler Icons
(MIT), FFmpeg (LGPL, used as a separate program). See [`licenses/`](licenses).
