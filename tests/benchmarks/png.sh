#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
html=$(realpath "$1")
inputs=$(realpath "$2")
work=$(mktemp -d)
echo "Outputs: $work"
cd "$work"
mkdir input compresso
python3 - "$here/webp-q90.json" <<'PY'
import json,sys
c=json.load(open(sys.argv[1]))
c["settings"].update(format="png",compression=dict(mode="lossless"))
json.dump(c,open("lossless.json","w"))
PY
compresso contract validate lossless.json --mode=oneShot --json >validated.json
mode=(-pix_fmt rgb24)
if [[ ${3:-} == alpha ]]; then
  mode=(-vf "format=rgba,drawbox=x=0:y=0:w=8:h=8:color=black@0.0:t=fill:replace=1" -pix_fmt rgba)
fi
for f in "$inputs"/{bigphoto,graphic,photo}.png; do
  ffmpeg -nostdin -v error -i "$f" -frames:v 1 "${mode[@]}" -compression_level 0 "input/$(basename "$f")"
done
sha256sum input/*.png > input.sha256
node "$here/browser.mjs" "$html" input browser png
compresso compress "$work/input" --contract="$work/lossless.json" --output="$work/compresso" --json > run.json
sha256sum --check input.sha256
