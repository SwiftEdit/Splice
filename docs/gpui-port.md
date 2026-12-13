# GPUI frontend

Splice has two frontends that draw the same editor state:

- **GPUI** (`apps/splice/src/gx/`, `crates/splice-ui/src/gp/`), the default.
- **egui** (`apps/splice/src/editor/`, `welcome.rs`, … and `crates/splice-ui/src/*.rs`).

Settings > Interface > Graphics engine picks one at start-up (restart
needed); `SPLICE_GRAPHICS=gpui|egui` overrides it.

Both must look the same, pixel for pixel where possible. The GPUI code is
a port of the egui code: same sizes, colours, fonts, texts and behaviour.

## Toolchain

GPUI comes from `github.com/zed-industries/gpui`, pinned to the revision
Zed uses, and needs Rust 1.100 (`rust-toolchain.toml`). Its web backend is
replaced by an empty crate (`third_party/gpui_platform_web_stub`) because it
pins `unicode-properties` to a version egui cannot use.

## Shared state, separate drawing

`crate::editor::Editor` holds everything (project, engine, selection, view
state). Logic lives in methods on it (`commands.rs`, `demo.rs`, …) and is
used by both frontends. Per frame, both call `Editor::tick`.

No egui types in new shared code. When a GPUI panel needs logic that is
buried in an egui drawing function, move that logic into a plain function
(or `Editor` method) next to it and call it from both frontends.

## How the GPUI editor is built

`gx::editor::EditorView` owns the `Editor`. Each panel is a module with
functions `fn show(v: &mut EditorView, window: &mut Window, cx: &mut
Context<EditorView>) -> impl IntoElement`, mirroring the egui module of the
same name.

- **Layout and widgets**: GPUI `div`s with the kit in `splice_ui::gp`:
  `widgets` (labels, buttons, icon buttons, toggles, badges, checkboxes,
  section headers, prop rows), `controls` (slider, drag value, combo box,
  menu button, popup menu, modal, splitter), `input::TextInput` (single-line
  text field entity, emits `InputEvent`).
- **Custom drawing** (timeline, viewers, meters, curves, pads): use
  `gx::editor::interactive_canvas(view, paint, input)`. `paint` gets the
  `EditorView`, a `splice_ui::gp::paint::Painter` and the canvas `Rect`;
  the painter takes egui geometry (`Rect`, `Pos2`, `Align2` from emath) and
  has `rect_filled`, `rect_stroke`, `line_segment`, `polyline`,
  `convex_polygon`, `circle_filled`, `text` (anchored like egui, returns the
  rect), `text_fit` (elided), `image`, `image_clipped`, `clip`. So egui
  painter code ports almost line by line. `input` gets `CanvasEvent`s
  (down, move, up, scroll) and returns `true` to redraw.
- **Colours**: `splice_ui::gp::theme` has the same constants as
  `splice_ui::theme`. egui `c.linear_multiply(f)` / `gamma_multiply(f)` →
  `theme::alpha(c, f)`.
- **Fonts**: `splice_ui::gp::fonts::{regular, semibold, mono}(size)` like
  egui's; on a div use `.font_id(&font)` (`widgets::FontExt`).
- **Images**: `splice_ui::gp::brand::render_image(w, h, rgba)` makes a GPUI
  image from RGBA pixels. Cache images (keyed by frame pointer or id), do
  not rebuild them every frame; drop replaced ones with `cx.drop_image`.
- **egui spacing**: item spacing 6 × 5, button padding 8 × 3, widget height
  20, corner radius 4. Body text 12.5, small 10.5, heading semibold 15,
  monospace 12.

## Speed

- Never block the UI thread; never decode or probe on it.
- The program viewer composites on the CPU at viewer size (GPUI has no
  textured meshes), via `editor::render::raster`, and uploads one image
  per new frame.
- During playback the window redraws every frame: keep per-frame work
  proportional to what is visible (clip only visible clips, cull offscreen
  rows, no allocations per clip when avoidable).
