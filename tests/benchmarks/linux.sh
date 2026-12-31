#!/usr/bin/env bash
# Run only inside an authorized test VM with an isolated, running CompressO GUI.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
html=$(realpath "$1")
inputs=$(realpath "$2")
work=$(mktemp -d)
echo "Outputs: $work"
contract="$here/webp-q90.json"
compresso contract validate "$contract" --mode=oneShot --json > "$work/validated.json"
mkdir "$work/input" "$work/compresso"
cp "$inputs"/{bigphoto,graphic,photo}.png "$work/input/"
cd "$work"
sha256sum input/*.png > input.sha256
node "$here/browser.mjs" "$html" input browser
# Explicit path to a new output directory to avoid any existing files.
compresso compress "$work/input" --contract="$contract" --output="$work/compresso" --json > run.json
sha256sum --check input.sha256
