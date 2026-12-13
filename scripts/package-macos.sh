#!/usr/bin/env bash
# Builds Splice.app for one macOS architecture and wraps it in a DMG
# (drag Splice into Applications).
#
#   scripts/package-macos.sh <rust-target> <ffmpeg-dir> <arch-label>
#   e.g. scripts/package-macos.sh aarch64-apple-darwin ffmpeg-mac arm64
#
# <ffmpeg-dir> holds the ffmpeg and ffprobe executables (optional files
# LICENSE-FFmpeg.txt / COPYING are copied into the licenses folder).
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=$1; FFDIR=$2; ARCH=$3
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
BUILD=${SPLICE_BUILD:-0}

cargo build --release --target "$TARGET" -p splice

STAGE=target/macos-$ARCH
APP="$STAGE/dmg/Splice.app"
rm -rf "$STAGE" && mkdir -p "$APP/Contents/MacOS/bin" "$APP/Contents/Resources/licenses" dist
cp "target/$TARGET/release/splice" "$APP/Contents/MacOS/splice"
cp "$FFDIR/ffmpeg" "$FFDIR/ffprobe" "$APP/Contents/MacOS/bin/"
chmod +x "$APP/Contents/MacOS/splice" "$APP/Contents/MacOS/bin/"*
cp assets/brand/splice.icns "$APP/Contents/Resources/splice.icns"
cp licenses/* "$APP/Contents/Resources/licenses/"
cp "$FFDIR"/LICENSE-FFmpeg.txt "$FFDIR"/COPYING "$APP/Contents/Resources/licenses/" 2>/dev/null || true

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Splice</string>
  <key>CFBundleDisplayName</key><string>Splice</string>
  <key>CFBundleIdentifier</key><string>com.swiftedit.splice</string>
  <key>CFBundleExecutable</key><string>splice</string>
  <key>CFBundleIconFile</key><string>splice</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>© 2026 SwiftEdit</string>
</dict>
</plist>
PLIST

# No Apple Developer ID: sign ad hoc so Apple Silicon runs the binaries.
codesign --force --deep --sign - "$APP"

ln -s /Applications "$STAGE/dmg/Applications"
OUT="dist/Splice-macOS-$ARCH.dmg"
rm -f "$OUT"
for i in 1 2 3; do
  hdiutil create -volname "Splice" -srcfolder "$STAGE/dmg" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$OUT" && break
  echo "hdiutil failed, retrying ($i)"; sleep 5
done
ls -l "$OUT"
