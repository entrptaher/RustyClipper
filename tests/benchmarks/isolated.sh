#!/bin/sh
# Compile the upstream function in a separate, disposable Cargo package.
# Pass an empty scratch path outside the RustyClipper checkout.
set -eu
mkdir "$1"
cd "$1"
mkdir src
base='https://raw.githubusercontent.com/codeforreal1/compressO/10eb42068cc69fe579ed0f2f73881ab8a1c3dbb0/src-tauri'
curl -fsSL "$base/src/core/image.rs" > image.rs
curl -fsSL "$base/Cargo.lock" > Cargo.lock
shasum -a 256 -c <<'HASHES'
94da3dfb9b2be178b9645ab466dcfe6af29a83e81d75ee90232095e2f38f0f67  image.rs
5bc2ff7a63d785ba41506a81633e2ba6bbce227e138c4a635d4e2a3d3a882f3f  Cargo.lock
HASHES
cat > Cargo.toml <<'TOML'
[package]
name="isolated-webp"
version="0.1.0"
edition="2021"
publish=false
[dependencies]
image={version="=0.25.9",default-features=false,features=["png","jpeg"]}
webp={version="=0.3.1",default-features=false}
libwebp-sys={version="=0.9.6"}
TOML
{
  echo 'use image::ImageReader; use std::fs;'
  sed -n '216,241p' image.rs
  echo 'fn main() {let a: Vec<_> = std::env::args().collect(); encode_webp_file(&a[1], &a[2], false, a[3].parse().unwrap()).unwrap();}'
} > src/main.rs
cargo build --release
