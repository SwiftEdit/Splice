#!/usr/bin/env bash
# Builds the Splice editor split into dynamic libraries and stages it in
#   target/dynamic/stage/   splice[.exe], the Splice libraries, Rust's std
#                           library and base.d89pak (built-in assets)
#
#   scripts/build-dynamic.sh [rust-target]     (default: the host)
#
# Libraries: splice_app (editor), splice_ui, splice_core, splice_media,
# splice_engine, splice_fx, splice_assets, d89_formats, splice_db (SQLite,
# nothing else links it) and splice_deps (all third-party crates).
# Rust libraries have no stable ABI: they only work with each other from the
# same build and compiler, so always ship the whole stage folder.
# LTO is off (it cannot cross library boundaries).
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=${1:-$(rustc -vV | sed -n 's/^host: //p')}
TDIR=target/dynamic
OUT="$TDIR/$TARGET/release"
STAGE="$TDIR/stage"

case "$TARGET" in
  *windows*) RPATH=""; EXE=".exe" ;;
  *apple*)   RPATH="-C link-arg=-Wl,-rpath,@executable_path"; EXE="" ;;
  *)         RPATH="-C link-arg=-Wl,-rpath,\$ORIGIN"; EXE="" ;;
esac

# --target keeps RUSTFLAGS away from build scripts and proc macros.
CARGO_PROFILE_RELEASE_LTO=false RUSTFLAGS="-C prefer-dynamic $RPATH ${RUSTFLAGS:-}" \
  cargo build --release -p splice --features splice/dynamic --target "$TARGET" --target-dir "$TDIR"

rm -rf "$STAGE" && mkdir -p "$STAGE"
cp "$OUT/splice$EXE" "$STAGE/"
for lib in "$OUT"/*.so "$OUT"/*.dylib "$OUT"/*.dll; do
  [[ -e "$lib" ]] && cp "$lib" "$STAGE/"
done
SYSLIB="$(rustc --print sysroot)/lib/rustlib/$TARGET/lib"
[[ "$TARGET" == *windows* ]] && SYSLIB="$(rustc --print sysroot)/bin"
cp "$SYSLIB"/*std-*.{so,dylib,dll} "$STAGE/" 2>/dev/null || true
ls "$STAGE"/*std-* >/dev/null || { echo "Rust std library not found in $SYSLIB" >&2; exit 1; }

cargo run --release -q -p splice-assets --bin splice-cook -- "$STAGE/base.d89pak"
echo "Dynamic build staged in $STAGE"
