#!/bin/sh
# Run with a trusted MediaWorker. Uses only disposable local media.
set -eu
cd "$(dirname "$0")/.."
worker=${1:-target/RustyClipper.app/Contents/Helpers/MediaWorker}
test -x "$worker" || { echo "Pass a compiled MediaWorker path" >&2; exit 2; }
root=$(mktemp -d "${TMPDIR:-/tmp}/smart-media.XXXXXXXX")
trap 'rm -rf "$root"' EXIT
swift tests/MediaFixtures.swift "$root/in"

run_worker() {
    dir="$root/$1"
    mkdir "$dir"
    printf '%s\n' "$4" > "$dir/recipe.json"
    result=0
    "$worker" "$root/in/$2" "$dir" "$3" > "$dir/log" || result=$?
    if [ "$result" -ne "${5:-0}" ]; then
        cat "$dir/log" >&2
        exit 1
    fi
}

run_worker smart Photo.jpg smart '{"smart":true}'
grep -E 'Sample PSNR [0-9]+[.][0-9] dB' "$dir/details"
test -s "$dir/result.jpg"
test ! -e "$dir/trial.jpg"
run_worker cap Photo.jpg smart '{"target":400000,"allow_resize":true}'
test "$(stat -f %z "$dir/result.jpg")" -le 400000
grep 'Sample PSNR' "$dir/details"
run_worker aggressive Photo.jpg aggressive '{}'
test -s "$dir/result.jpg"
run_worker lossless Photo.jpg lossless '{}' 2
grep 'Original kept' "$dir/log"
test ! -e "$dir/result.jpg"

run_worker movie Recording.mov smart '{"allow_resize":true}'
grep '1280 × 720.*kbps' "$dir/details"
run_worker smaller Recording.mov aggressive '{}'
grep 'kbps' "$dir/details"
run_worker extreme Recording.mov smart '{"target":1000,"allow_resize":true}' 2
grep 'Quality risk.*Try ~.*or trim' "$dir/log"
test ! -e "$dir/result.mp4"
run_worker trim Recording.mov smart '{"target":1000,"allow_resize":true,"end":0.3}' 2
grep 'Quality risk.*Try ~.*or trim' "$dir/log"
# This generated clip is shorter after trimming. Its suggested cap must fall.
test "$(awk '/Try ~/{sub(/.*~/,"");print $1}' "$root/trim/log")" -lt \
     "$(awk '/Try ~/{sub(/.*~/,"");print $1}' "$root/extreme/log")"

if command -v ffmpeg >/dev/null; then
    ffmpeg -v error -f lavfi -i 'testsrc2=size=2560x1440:rate=25' -frames:v 12 \
        -c:v libx264 -preset ultrafast -pix_fmt yuv420p "$root/in/large.mp4"
    run_worker large large.mp4 smart '{"allow_resize":true}'
    grep '2560 × 1440' "$dir/details"

    ffmpeg -v error -f lavfi -i 'color=c=black:size=1280x720:rate=30' -t 10 \
        -c:v libx264 -pix_fmt yuv420p "$root/in/tiny.mp4"
    bytes=$(stat -f %z "$root/in/tiny.mp4")
    run_worker fits tiny.mp4 smart "{\"target\":$bytes,\"allow_resize\":true}"
    grep '1280 × 720' "$dir/details"
    if grep -q 'risk' "$dir/details"; then exit 1; fi
fi

echo "Smart media checks passed"
