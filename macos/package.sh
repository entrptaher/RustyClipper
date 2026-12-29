#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --locked --release --bin bloodyclipper
bundle="$CARGO_TARGET_DIR/BloodyClipper.app"
contents="$bundle/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" "$contents/Helpers"
sh macos/compile-worker.sh "$CARGO_TARGET_DIR/MediaWorker" "$CARGO_TARGET_DIR/SwiftCache"
codesign --force --sign - --timestamp=none "$CARGO_TARGET_DIR/MediaWorker"
mv "$CARGO_TARGET_DIR/MediaWorker" "$contents/Helpers/MediaWorker"
cp macos/Info.plist "$contents/Info.plist"
webp="${WEBP_PREFIX:-/opt/homebrew/opt/webp}"
if [ -f "$webp/COPYING" ]; then
  cp "$webp/COPYING" "$contents/Resources/WebP-LICENSE"
fi
cp -R "macos/Compress with BloodyClipper.workflow" "$CARGO_TARGET_DIR/"
# Strip the bundle copy independently of Cargo's optional rust-objcopy step.
/usr/bin/strip -o "$CARGO_TARGET_DIR/bloodyclipper-stripped" "$CARGO_TARGET_DIR/release/bloodyclipper"
mv "$CARGO_TARGET_DIR/bloodyclipper-stripped" "$contents/MacOS/bloodyclipper"
icons="$CARGO_TARGET_DIR/BloodyClipper.iconset"
swift -module-cache-path "$CARGO_TARGET_DIR/SwiftCache" macos/icon.swift "$icons"
iconutil -c icns "$icons" -o "$contents/Resources/BloodyClipper.icns"
codesign --force --sign - --timestamp=none "$bundle"
codesign --verify --strict "$bundle"
printf 'Built %s\n' "$bundle"
