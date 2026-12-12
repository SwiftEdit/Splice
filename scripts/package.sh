#!/usr/bin/env bash
# Builds Splice in release mode and produces the single-file installer
#   dist/Splice-Setup-<version>-<os>[.exe]
#
# Options (environment variables):
#   FFMPEG_BIN_DIR=<dir>   bundle ffmpeg + ffprobe from this folder (recommended
#                          on Windows: a "shared" LGPL build's bin folder)
#   WITH_DEMO=1            generate and bundle the demo media
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
EXT=""; OS=linux
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) EXT=".exe"; OS=windows ;;
  Darwin) OS=macos ;;
esac

cargo build --release -p splice -p splice-installer

STAGE=target/package/payload
rm -rf target/package && mkdir -p "$STAGE/licenses" dist
cp "target/release/splice$EXT" "$STAGE/"
cp assets/brand/splice-256.png "$STAGE/splice.png"
cp assets/brand/splice.ico "$STAGE/"
cp licenses/* "$STAGE/licenses/"
if [[ -n "${FFMPEG_BIN_DIR:-}" ]]; then
  mkdir -p "$STAGE/bin"
  cp "$FFMPEG_BIN_DIR"/ffmpeg"$EXT" "$FFMPEG_BIN_DIR"/ffprobe"$EXT" "$STAGE/bin/"
  # shared builds ship their libraries next to the executables
  cp "$FFMPEG_BIN_DIR"/*.dll "$STAGE/bin/" 2>/dev/null || true
  cp "$FFMPEG_BIN_DIR"/../LICENSE-FFmpeg.txt "$STAGE/licenses/" 2>/dev/null || true
fi
if [[ "${WITH_DEMO:-0}" == "1" ]]; then
  scripts/make-demo-media.sh "$STAGE/demo-media"
fi

OUT="dist/Splice-Setup-$VERSION-$OS$EXT"
"target/release/splice-pack$EXT" "target/release/splice-setup$EXT" "$STAGE" "$OUT"
chmod +x "$OUT" 2>/dev/null || true
echo "Installer ready: $OUT"
