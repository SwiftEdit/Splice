#!/bin/bash
# Download Instrument Sans and Red Hat Mono fonts from Google Fonts
set -e

FONT_DIR="$(cd "$(dirname "$0")/.." && pwd)/assets/fonts"

echo "=== Downloading fonts ==="

# Instrument Sans
echo ">> Instrument Sans..."
mkdir -p "$FONT_DIR/InstrumentSans"
curl -L -o /tmp/instrument-sans.zip \
    "https://fonts.google.com/download?family=Instrument+Sans"
unzip -o /tmp/instrument-sans.zip -d /tmp/instrument-sans
cp /tmp/instrument-sans/static/*.ttf "$FONT_DIR/InstrumentSans/" 2>/dev/null || \
cp /tmp/instrument-sans/*.ttf "$FONT_DIR/InstrumentSans/" 2>/dev/null || true
rm -rf /tmp/instrument-sans /tmp/instrument-sans.zip

# Red Hat Mono
echo ">> Red Hat Mono..."
mkdir -p "$FONT_DIR/RedHatMono"
curl -L -o /tmp/red-hat-mono.zip \
    "https://fonts.google.com/download?family=Red+Hat+Mono"
unzip -o /tmp/red-hat-mono.zip -d /tmp/red-hat-mono
cp /tmp/red-hat-mono/static/*.ttf "$FONT_DIR/RedHatMono/" 2>/dev/null || \
cp /tmp/red-hat-mono/*.ttf "$FONT_DIR/RedHatMono/" 2>/dev/null || true
rm -rf /tmp/red-hat-mono /tmp/red-hat-mono.zip

echo "=== Fonts downloaded ==="
ls -la "$FONT_DIR/InstrumentSans/"
ls -la "$FONT_DIR/RedHatMono/"
