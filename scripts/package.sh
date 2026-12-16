#!/usr/bin/env bash
# Builds Splice in release mode and produces the single-file installer
#   dist/Splice-Setup-<version>-<os>[.exe]
# The editor is installed as splice[.exe] + its dynamic libraries +
# base.d89pak; the installer itself stays one file (all of it is its payload).
#
# Options (environment variables):
#   FFMPEG_BIN_DIR=<dir>   bundle ffmpeg + ffprobe from this folder (recommended
#                          on Windows: a "shared" LGPL build's bin folder)
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
EXT=""; OS=linux
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) EXT=".exe"; OS=windows ;;
  Darwin) OS=macos ;;
esac

# Editor: split into dynamic libraries (see build-dynamic.sh).
scripts/build-dynamic.sh
# Installer: one static executable; the payload goes inside it.
cargo build --release -p splice-installer

STAGE=target/package/payload
rm -rf target/package && mkdir -p "$STAGE/licenses" dist
cp target/dynamic/stage/* "$STAGE/"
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

OUT="dist/Splice-Setup-$VERSION-$OS$EXT"
"target/release/splice-pack$EXT" "target/release/splice-setup$EXT" "$STAGE" "$OUT"
chmod +x "$OUT" 2>/dev/null || true
echo "Installer ready: $OUT"
