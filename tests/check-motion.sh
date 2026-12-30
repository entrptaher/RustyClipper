#!/bin/sh
# Compare the two software renderers in one process. No window, clipboard or GPU.
# Run after cargo fetch. The reference is the last revision before this change.
set -eu
cd "$(dirname "$0")/.."
base=${1:-8f277307c8f9ac66d9a36ded7470946076e5dc36}
printf 'Comparing %s with the working tree using %s\n' "$(git rev-parse --short "$base")" "$(rustc --version)"
work=$(mktemp -d "${TMPDIR:-/tmp}/rusty-motion.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/src"
cp Cargo.lock "$work/"
mkdir "$work/assets"
cp assets/fold.png "$work/assets/" # Use the same texture for both runs.
cat > "$work/Cargo.toml" <<'TOML'
[package]
name = "motion-check"
version = "0.1.0"
edition = "2024"

[dependencies]
png = "0.18"

[profile.release]
opt-level = "z"
codegen-units = 1
lto = "fat"
panic = "abort"
strip = "none"
TOML

# Compile only the CPU raster functions from both revisions. The regular Rune
# host, spring scheduling and texture uploads are outside this measurement.
git show "$base:src/liquid.rs" > "$work/before.rs"
git show "$base:src/liquid/zone.rs" > "$work/zone.rs"
renderer() {
    sed -n '/^fn folded(/,/^#\[cfg(test)\]/{ /^#\[cfg(test)\]/!p; }' "$1"
    sed -n '/^const WIDTH:/,/^const IMPACT:/p; /^fn ease(/,/^}/p; /^fn draw(/,/^#\[cfg(test)\]/{ /^#\[cfg(test)\]/!p; }' "$2" | sed 's/^fn draw(/pub fn draw(/'
}
renderer "$work/before.rs" "$work/zone.rs" > "$work/src/before.rs"
renderer src/liquid.rs src/liquid/zone.rs > "$work/src/after.rs"
cat > "$work/src/main.rs" <<'RS'
mod before;
mod after;

use std::{hint::black_box, time::Instant};
const BYTES: usize = 288 * 152 * 4;
const FRAMES: usize = 240;

fn compare(name: &str, old: fn(&mut [u8], f32), new: fn(&mut [u8], f32)) {
    let mut buffer = vec![0; BYTES];
    let mut times = [Vec::new(), Vec::new()];
    // ABBA ordering balances warmup and frequency changes.
    for index in [0, 1, 1, 0].repeat(6) {
        let render = [old, new][index];
        let start = Instant::now();
        for frame in 0..FRAMES {
            render(&mut buffer, black_box(frame as f32 / FRAMES as f32));
        }
        times[index].push(start.elapsed().as_nanos() as f64 / FRAMES as f64 / 1000.);
    }
    let [a,b] = times.map(|mut v| {
        v.sort_by(f64::total_cmp);
        (v[5] + v[6]) / 2.
    });
    println!("{name} median µs/frame {a:.1} → {b:.1} ({:+.1}%)", 100. * (b/a - 1.));
}

fn main() {
    let mut a = vec![0; BYTES];
    let mut b = vec![0; BYTES];
    for i in 0..288 {
        let phase = i as f32 / 288.;
        let stretch = -0.36 + 0.49 * phase;
        let lean = (8. * phase).cos() * 0.12;
        for side in [44, 96, 152] {
            assert!(before::render(side, stretch, lean) == after::render(side, stretch, lean),
                    "icon of size {side}, frame {i}");
        }
        a.fill(0);
        b.fill(0);
        before::draw(&mut a, phase * 1.2, 1., lean * 8.);
        after::draw(&mut b, phase * 1.2, 1., lean * 8.);
        assert!(a == b, "zone frame {i}");
    }
    println!("All 1,152 RGBA frames matched. 12 rounds of {FRAMES} frames per version.");
    compare("Icon 152×152",
        |_, t| { black_box(before::render(152, -0.32 + 0.38*t, (8.*t).cos()*0.10)); },
        |_, t| { black_box(after::render(152, -0.32 + 0.38*t, (8.*t).cos()*0.10)); });
    compare("Drop zone 288×152",
        |buf, t| { buf.fill(0); before::draw(buf, t*1.2, 1., (8.*t).cos()*0.8); black_box(buf); },
        |buf, t| { buf.fill(0); after::draw(buf, t*1.2, 1., (8.*t).cos()*0.8); black_box(buf); });
}
RS
cargo run --offline --release --manifest-path "$work/Cargo.toml" --target-dir "$work/target"
