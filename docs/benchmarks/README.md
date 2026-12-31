# Matched compression tests · 30 December 2026

**CompressO produced 33.3% fewer bytes in the lossless PNG test.** RustyClipper's browser edition and CompressO both preserved every decoded pixel. The lossy WebP results require a separate interpretation because the encoders handled color profiles differently.

### Product comparison on Linux

Both products used the same three input files in each run on a 4 vCPU, 8 GiB Linux VM. RustyClipper used the [offline web app](../../web/index.html) in Chromium 154.0.8037.57. CompressO 4.3.0 ran through its installed CLI and desktop service inside an isolated Xvfb display. The CLI validated both explicit contracts without warnings. We rechecked input hashes after each run and decoded both sets of exports inside the VM. File size and fidelity are the outcomes here. We did not measure latency.

[File sizes, SHA-256 digests, dimensions, contracts, chunk inventory and decoded checks](linux-results.json) · [WebP contract](../../tests/benchmarks/webp-q90.json) · [Measurement code](../../tests/benchmarks/measure.py)

### Lossless PNG

Each source was prepared as an uncompressed 8-bit PNG. Both apps received the same bytes and exported PNG at the original dimensions with no byte cap, transforms, crop, resize, ICC or personal metadata. All nine images in the primary run (three inputs and six results) decoded to the expected RGBA values.

| Fixture | RustyClipper web | CompressO |
|---|---:|---:|
| 1920 × 1080 | 1,269,530 B | 849,684 B |
| 1280 × 720 | 126,621 B | 81,777 B |
| 3840 × 2160 | 3,780,127 B | 2,519,464 B |
| **Total** | **5,176,278 B** | **3,450,925 B** |

These are identical output requirements, with different internal PNG layouts. Chromium wrote RGBA, including the opaque alpha channel. CompressO wrote RGB. A second run added an 8 × 8 transparent black square to each image. Both preserved transparency exactly, with totals of 5,176,393 B and 3,451,024 B respectively. CompressO used RGB and a transparency key (tRNS). The apps do not expose identical filtering or compression effort controls. The result identifies a browser optimization opportunity. It says nothing about RustyClipper’s native PNG engine.

### WebP quality 90

The same normalized RGB PNGs were supplied to both. Both selected lossy WebP at 90, source dimensions, no transformations, no byte budget. No EXIF or XMP survived. Chromium added a 456-byte ICC payload to each result while CompressO wrote no profile. All three VP8 payload hashes also differed. Color profile overhead alone cannot explain the differences.

| Fixture | RustyClipper web | CompressO | RGB PSNR, web / CompressO |
|---|---:|---:|---:|
| 1920 × 1080 | 117,642 B | 137,896 B | 28.76 / 28.61 dB |
| 1280 × 720 | 37,214 B | 37,792 B | 31.56 / 31.38 dB |
| 3840 × 2160 | 345,746 B | 444,838 B | 29.98 / 29.81 dB |
| **Total** | **500,602 B** | **620,526 B** | |

The browser saved 119,924 bytes on this sample. Quality sliders alone cannot establish an identical encoder configuration. We decoded both WebP files per source through the same libwebp decoder, without display color management. PSNR describes pixel error, not perceived visual quality. Treat this as an observed difference under the same user-facing quality setting, outside the strict parity result.

## Separate WebP encoder control

**Three image conversions, three byte-for-byte ties.** We ran RustyClipper build 12 on macOS, the isolated WebP encoder function from [CompressO 4.3.0](https://github.com/codeforreal1/compressO/blob/10eb42068cc69fe579ed0f2f73881ab8a1c3dbb0/src-tauri/src/core/image.rs#L216-L241) and a separate cwebp 1.6.0 control. All produced the same SHA-256 digest for each image. [Output hashes, source fingerprints and decoded quality](webp-q90.json)

| Synthetic input | Dimensions | RustyClipper | CompressO encoder | cwebp | RGB PSNR |
|---|---:|---:|---:|---:|---:|
| Photo-like pattern | 1920 × 1080 | 117,564 B | 117,564 B | 117,564 B | 28.76 dB |
| Test graphic | 1280 × 720 | 36,754 B | 36,754 B | 36,754 B | 31.55 dB |
| Large photo-like pattern | 3840 × 2160 | 346,052 B | 346,052 B | 346,052 B | 29.98 dB |
| **Total** | | **500,370 B** | **500,370 B** | **500,370 B** | |

All three inputs were decoded once from the [original fixture suite](../capability-comparison.md) into plain 8-bit RGB PNGs using Pillow 12.2.0. Each program received the exact same PNG files. This isolates WebP conversion from JPEG decoder differences. Output was lossy WebP quality 90 at source dimensions, no resizing, cropping, rotation, metadata or byte budget. RustyClipper High maps to libwebp 90. Its smart graphic floor of 88 therefore never changes the setting. The [Mac encoder](../../macos/MediaWorker.swift) and CompressO both use libwebp. PSNR compares decoded RGB with the normalized source. Equal output files guarantee equal decoded quality here, even though the output is lossy.

The CompressO measurement covers its exact encoding function compiled separately with its pinned image, webp and libwebp-sys versions. It excludes the GUI, preprocessing, queue, conversions outside that function, and postprocessing. It cannot settle app speed or all-format superiority. The earlier [Linux tests](../capability-comparison.md) used different output formats and quality policies and cannot establish a matched-settings winner.

## Reproduce on macOS

Use a build with WebP enabled, Python 3 with Pillow, cwebp, Rust, curl and shasum. Point FIXTURES to the archived photo.jpg, graphic.png and bigphoto.jpg. Compare source hashes before treating a new run as an exact replay. If the originals are unavailable, regenerate a comparable corpus below. The original FFmpeg commands can produce different bytes across platforms and releases.

```sh
FIXTURES=$(mktemp -d)
ffmpeg -v error -f lavfi -i mandelbrot=size=1920x1080:rate=1 -frames:v 1 -q:v 2 "$FIXTURES/photo.jpg"
ffmpeg -v error -f lavfi -i mandelbrot=size=3840x2160:rate=1 -frames:v 1 -q:v 1 "$FIXTURES/bigphoto.jpg"
ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=1 -frames:v 1 "$FIXTURES/graphic.png"
```

```sh
scratch=$(mktemp -d)
sh tests/benchmarks/isolated.sh "$scratch/upstream"
python3 tests/benchmarks/matched.py "$FIXTURES" "$scratch/run" \
  --isolated "$scratch/upstream/target/release/isolated-webp"
```

The isolated script downloads and verifies pinned public source and a dependency lockfile in scratch storage. The upstream code stays out of the RustyClipper product. Omit the first command and the --isolated option for a cwebp-only check.

## Reproduce on Linux

Use an isolated running CompressO 4.3.0, its CLI, Chromium, Playwright Core, Node.js, Python, libwebp and FFmpeg. Set PLAYWRIGHT_CORE to an absolute module entry if necessary and CHROME to the browser executable. Stage the prepared PNG inputs from the macOS procedure above in a directory named by INPUTS. The [contract schema](https://github.com/codeforreal1/compressO/blob/10eb42068cc69fe579ed0f2f73881ab8a1c3dbb0/src/contract/spec.ts#L199-L216) defines the settings. Each command below prints a fresh output directory. Assign these paths to WEBP, RGB and ALPHA in that order for the measurement command.

```sh
bash tests/benchmarks/linux.sh web/index.html "$INPUTS"
bash tests/benchmarks/png.sh web/index.html "$INPUTS"
bash tests/benchmarks/png.sh web/index.html "$INPUTS" alpha
python3 tests/benchmarks/measure.py "$WEBP" "$RGB" "$ALPHA"
```

The published results use [the build 12 page](https://github.com/entrptaher/RustyClipper/blob/c2ab713/web/index.html). To repeat that run, extract it with `git show c2ab713:web/index.html > "$scratch/build-12.html"` and use that path in place of `web/index.html`. Its SHA-256 was `8445ea3e572d8c14055c3c15997845a7a4f17cf1520d644a7ce86e79792e6037`. Results may vary with browser and encoder versions. The runner assumes CompressO’s standard filename template. It never starts or resumes a VM.
