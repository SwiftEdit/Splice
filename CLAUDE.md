# Splice (by SwiftEdit)

Video editor written entirely in **Rust** (Cargo workspace). Two UI frontends
over the same editor state: **GPUI** (default) and **egui/eframe 0.38**, chosen in
Settings > Interface > Graphics engine (`SPLICE_GRAPHICS=gpui|egui` overrides).
See `docs/gpui-port.md`.

## Structure
```
crates/splice-core     data model, edits, undo, speaker layouts (ChannelLayout = FFmpeg channel mask), PanMatrix
crates/splice-media    FFmpeg/ffprobe as a subprocess (probe, decode, waveform, thumbnails)
crates/splice-engine   playback: frame cache, prefetch, mixer, cpal output
crates/splice-fx       video effects, colour, looks (CPU, same code for viewer and render)
crates/splice-ui       theme, fonts, icons, logo (shared); `gp/` = the GPUI kit
crates/splice-db       the only crate that links SQLite (small non-generic API)
crates/splice-assets   built-in assets (fonts, logo) from base.d89pak; `splice-cook` builds the pak
crates/d89_formats     `.d89pak` format, copied from gmrze's Divided '89 (pak only, + from_bytes)
crates/splice-deps     dynamic builds only: shared third-party crates in one library
crates/splice-deps-egui / -gpui   dynamic builds only: egui+eframe / gpui+gpui_platform, each its own library
apps/splice            editor library `splice_app` + thin `splice` exe; `gx/` = GPUI frontend
apps/splice-installer  splice-setup (installer), splice-pack (packer); `gx/` = GPUI frontend (`SPLICE_GRAPHICS=egui` for egui)
assets/                fonts, brand (logo SVG, .ico, .icns, PNGs)
scripts/               make-demo-media.sh, build-dynamic.sh, deps-overlap.sh, package.sh (installer), package-macos.sh (DMG)
docs/screenshots/      screenshots for the README
docs/project-format/   Splice Project Format (v2: project folder, RON + SQLite, ticks); update on format changes
```

## Rules
- Everything stays in Rust; no C++/Qt.
- Both frontends must look and behave the same: change a panel in egui
  (`apps/splice/src/editor/…`) and GPUI (`apps/splice/src/gx/…`) together.
- Rust 1.100 (`rust-toolchain.toml`), needed by GPUI.
- No interruptions during playback: never block the UI or audio thread, never
  invalidate the frame cache because of an edit (keys are source positions).
- Keep modules small and focused (one topic per file, ~150 lines as a guideline).
- UI texts in English, short and meaningful, no marketing phrases, no
  features that don't exist.
- Release builds of the editor are split into dynamic libraries
  (`scripts/build-dynamic.sh`, feature `splice/dynamic`): one per crate,
  plus `splice_deps` (shared third-party), `splice_deps_egui`,
  `splice_deps_gpui` (kept apart so no DLL nears Windows' 65,535-export
  limit; largest ~12k) and Rust's std library. Rules: a new library crate
  gets `crate-type = ["rlib", "dylib"]`, a `dynamic` feature and
  `#[cfg(feature = "dynamic")] use splice_deps as _;` (UI crates also the
  egui/gpui ones); a new third-party crate goes into `splice-deps` too (else
  two libraries link it and the build fails). After updating egui or GPUI
  run `scripts/deps-overlap.sh` and add what it lists to `splice-deps`. SQLite only through `splice-db`. The libraries only
  work with each other from the same build: always ship the whole set.
  The installer stays one static executable (everything else is its payload).
- Built-in assets come from `base.d89pak` next to the exe (`splice_assets::require`),
  never `include_bytes!`; logical path = path below `assets/`.
- Logo: flat colors, no gradients (`assets/brand/splice-logo.svg`); after
  changes run `cargo run -p splice-ui --example export_icons -- assets/brand`.

## Commands
```bash
cargo run --release -p splice
cargo test --workspace
scripts/build-dynamic.sh        # split editor → target/dynamic/stage/
scripts/package.sh              # one-file installer → dist/
```
Screenshots: `SPLICE_AUTOPILOT=<dir> SPLICE_DEMO_MEDIA=<dir>` (editor) and
`SPLICE_INSTALLER_AUTOPILOT=<dir>` (installer, always the egui version) produce PNGs automatically.
