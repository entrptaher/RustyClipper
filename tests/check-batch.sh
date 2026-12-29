#!/bin/sh
# Run in a logged-in macOS session. Only generated files enter the tray.
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --locked --features tooling --bin bloodyclipper
root=$(mktemp -d "$CARGO_TARGET_DIR/batch-test.XXXXXX")
swift -module-cache-path "$CARGO_TARGET_DIR/SwiftCache" tests/MediaFixtures.swift "$root"
cd "$root"
cat > flow.json <<'EOF'
[
  {"t":0.01, "type":"tap", "key":"drop"},
  {"t":0.8, "type":"tap", "key":"pause"},
  {"t":1.5, "drop_files":{"key":"tray","paths":["Book.pdf","Recording.mov","Photo.jpg"]}},
  {"t":2.2, "type":"tap", "key":"compress"}
]
EOF
export BLOODYCLIPPER_TEST_SETTINGS='{"profile":{"name":"2 MB total","limits":{"total":2000000},"recipe":{"allow_resize":true}}}'
"$CARGO_TARGET_DIR/debug/bloodyclipper" --script flow.json --realtime --frames 1800 \
    --size 458x411 --scale 2 --tree tray.json --snap tray.png
set -- ./*.small.*
[ "$#" -eq 3 ]
total=0
for file do
    size=$(stat -f %z "$file")
    [ "$size" -gt 0 ]
    total=$((total + size))
done
[ "$total" -le 2000000 ]
grep -q "3 ready" tray.json
printf 'Verified %d files totalling %d bytes. Test artifacts in %s\n' "$#" "$total" "$root"
