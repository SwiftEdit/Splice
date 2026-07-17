# SwiftEdit Video

A cross-platform professional video editor built with C++17 and Qt 6 Widgets.

## Build System
- **CMake** with **vcpkg** manifest mode for dependency management
- vcpkg is added as a git submodule
- Cross-platform: Windows (MSVC) and macOS (Clang)

## Dependencies
- **Qt 6.7+** — UI framework (Widgets), dynamically linked (LGPL)
- **FFmpeg** — Video/audio decoding, encoding, muxing (via vcpkg, LGPL, dynamic)
- **OpenCV** — Computer vision, video filters, effects (via vcpkg, Apache 2.0)
- **MLT Framework** — Multimedia timeline editing framework (via vcpkg, LGPL, dynamic)
- **PortAudio** — Low-latency audio I/O (via vcpkg, MIT)

All LGPL libraries (Qt, FFmpeg, MLT) MUST be dynamically linked.

## Project Structure
```
src/                    — Source code
assets/fonts/           — Instrument Sans (UI), Red Hat Mono (timecodes)
assets/icons/           — Tabler Icons (SVG, MIT)
assets/styles/          — QSS stylesheets (dark theme)
resources/              — Qt resource files (.qrc)
licenses/               — Third-party licenses (displayed in app)
```

## Code Style & Rules
- C++17 standard
- PascalCase for classes, camelCase for methods/variables
- Header files: `.h`, source files: `.cpp`
- **Files must not exceed ~50 lines** (with rare exceptions for complex logic)
- Keep code extremely modular — split into small, focused files
- One class per file pair (.h/.cpp)
- Prefer composition over inheritance
- Qt Widgets-based UI with custom dark QSS theme
- Fonts: Instrument Sans (UI text), Red Hat Mono (timecodes, technical)
- Icons: Tabler Icons (SVG, MIT licensed)

## Building
```bash
git submodule update --init --recursive
cmake --preset default
cmake --build --preset default
```
