# Splice (by SwiftEdit)

Video editor written entirely in **Rust** (Cargo workspace, egui/eframe 0.38).

## Structure
```
crates/splice-core     data model, edits, undo, speaker layouts (ChannelLayout = FFmpeg channel mask), PanMatrix
crates/splice-media    FFmpeg/ffprobe as a subprocess (probe, decode, waveform, thumbnails)
crates/splice-engine   playback: frame cache, prefetch, mixer, cpal output
crates/splice-fx       video effects, colour, looks (CPU, same code for viewer and render)
crates/splice-ui       theme, fonts, icons, logo (shared)
apps/splice            editor app (splash → start window → editor)
apps/splice-installer  splice-setup (installer), splice-pack (packer)
assets/                fonts, brand (logo SVG, .ico, .icns, PNGs)
scripts/               make-demo-media.sh, package.sh (installer), package-macos.sh (DMG)
docs/screenshots/      screenshots for the README
```

## Rules
- Everything stays in Rust; no C++/Qt.
- No interruptions during playback: never block the UI or audio thread, never
  invalidate the frame cache because of an edit (keys are source positions).
- Keep modules small and focused (one topic per file, ~150 lines as a guideline).
- UI texts in English, short and meaningful, no marketing phrases, no
  features that don't exist.
- Logo: flat colors, no gradients (`assets/brand/splice-logo.svg`); after
  changes run `cargo run -p splice-ui --example export_icons -- assets/brand`.

## Commands
```bash
cargo run --release -p splice
cargo test --workspace
scripts/package.sh              # installer → dist/
```
Screenshots: `SPLICE_AUTOPILOT=<dir> SPLICE_DEMO_MEDIA=<dir>` (editor) and
`SPLICE_INSTALLER_AUTOPILOT=<dir>` (installer) produce PNGs automatically.
