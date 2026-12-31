# RustyClipper capability comparison — 2026-12-30

[Current workflow comparison](comparison.md) · [Build 12 guide](../README.md)

This notebook records earlier experiments. The browser comparisons predate the new artwork, offline cache and Share action. Only CompressO was run head to head. The competitor file sizes come from recorded test notes. The original competitor binaries and outputs are not bundled here.

## How to read this

Three claim levels are used throughout, and they are not mixed:

- **TESTED** — I ran it and have the artifact. Numbers come from `report.json` files and file sizes on disk.
- **VERIFIED** — I read the primary source (source code in this repo, or a competitor's own JSON schema / release page). Not executed.
- **UNVERIFIED** — a vendor or third-party claim I did not check.

## Where the numbers come from

The browser tests ran in isolated Linux and Windows VMs. The native batch ran separately on a Mac.

| Box | Spec | Browser |
|---|---|---|
| `bc-linux` | Debian, 4 vCPU, 8 GB RAM | system Chromium, headed on Xvfb |
| `bc-windows` | Windows, Edge 159.0.4402.78 | headless |

Timings are elapsed wall time inside the test environment. Fixture creation, transfers and remote desktop latency are excluded. VM contention, browser version, media duration, hardware codecs and output format can affect the result.

One timing caveat that does matter: our browser edition encodes video in **real time** with
`MediaRecorder`, so a clip takes at least its own duration and the tab must stay visible.
CompressO uses FFmpeg and is not real-time-bound.

## The fixtures (identical on both sides, 7,260,213 bytes total)

| File | Bytes | What it is |
|---|---|---|
| `photo.jpg` | 298,478 | synthetic photo-like JPEG |
| `bigphoto.jpg` | 911,018 | 3840×2160 JPEG |
| `graphic.png` | 106,840 | flat-colour PNG |
| `clip.webm` | 1,881,400 | VP9/Opus, 8 s |
| `clip.mp4` | 4,062,477 | H.264/AAC, 8 s |

---

## 1. RustyClipper: what works, what does not

### Native macOS app

| Capability | Status | Evidence |
|---|---|---|
| PNG, lossless, pixel-verified | **VERIFIED** | `src/engine.rs` — oxipng, re-decodes output and compares pixels + colour metadata before accepting |
| JPEG / HEIC / AVIF / WebP / animated GIF / SVG-preserve | **VERIFIED** | `macos/MediaWorker.swift:290-359` |
| PDF | **VERIFIED** | `macos/MediaWorker.swift:370-379` — rejects encrypted, interactive and signed PDFs |
| Video (MP4/MOV) and audio-only M4A | **VERIFIED** | `macos/MediaWorker.swift:571-593` — AVAssetExportSession preset ladder + `fileLengthLimit` |
| **Hit a hard size cap** | **VERIFIED** | `macos/MediaWorker.swift:674-722` — bisection search over quality/resize, accepts within 98.5 % of the limit, else `Cannot fit within this limit.` |
| Watched folder | **VERIFIED** | `src/watch.rs`, 2 s poll |
| Queue, presets/profiles, exclusions, retention, global shortcut, notifications | **VERIFIED** | `src/queue.rs`, `src/settings.rs:48-63` |
| Clipboard monitoring | **VERIFIED** | `src/clipboard.rs` |
| Finder Quick Action | **VERIFIED** | `macos/Compress with RustyClipper.workflow` |
| Metadata: keep by default, strip **and verify** for private copies | **VERIFIED** | `macos/MediaWorker.swift:339-367` |
| WebP **encoding** | **CONDITIONAL** | `macos/compile-worker.sh:9` only defines `HAS_WEBP` if Homebrew's static `webp` libs exist. Without them the app throws `WebP encoder missing from this build.` |
| CLI for compressing files | **TESTED** | `rustyclipper compress` — `src/cli.rs`. Same engine, recipe and `policy::allocate` + `save_verified` path as the GUI. 2 MB total on the three fixtures → **1,655,068 B, byte-identical to the app's own end-to-end result.** Also verified: per-file cap, `--format` (png/heic/webp checked by magic bytes), `--max-edge`, `--strip`, `--out`, `--json`, `-q`, `--`, `=`-form values, no-clobber output, exit codes 0/1/2 |
| MCP server | **TESTED** | `rustyclipper mcp` — `src/mcp.rs`, stdio, one `compress` tool. Answers both the current revision (2026-07-28: `server/discover`, per-request version) and the legacy handshake (`initialize`, `ping`). Verified: 8 requests → 7 replies (notification gets none), stdout is JSON-RPC only, stderr empty, `-32022` with both sides on a bad version, `-32602` unknown tool, `-32601` unknown method, `-32700` parse error, and the same **1,655,068 B** through `tools/call` |
| Compression history | **DOES NOT EXIST** | no match in `src/*.rs` |
| Linux / Windows | **Native build unavailable** | **TESTED**: `cargo check` on Linux exits 101, `panicked at build.rs:23:10: compiling AppKit views: Os { code: 2, kind: NotFound }`. `build.rs` calls `xcrun swiftc` unconditionally, `src/` has zero `target_os` cfg gates, and `src/clipboard.rs` imports `objc2_app_kit` unconditionally |

### Offline browser edition (`web/index.html`)

| Capability | Status | Evidence |
|---|---|---|
| Runs on Linux | **TESTED** | Chromium on `bc-linux`, 5/5 files, screen recording kept |
| Runs on Windows | **TESTED** | Edge 159 on `bc-windows`, 5/5 files, page recording kept |
| PNG/JPEG/WebP in, WebP out | **TESTED** | byte sizes below |
| Browser-playable video in, VP9/Opus WebM out | **TESTED** | ffprobe on outputs: VP9 + Opus, 1280×720 |
| Per-file cap | **TESTED** | works at 1 MB and at 0.5 MB on all five files |
| Batch-total cap | **TESTED** | works |
| Per-file cap on video below ~1 MB | **TESTED — fixed 2026-12-30** | at 0.5 MB: `clip.webm` 476,015 B at 1012×570, `clip.mp4` 458,604 B at 1024×576, both VP9 + Opus, 5/5. See §9 for why the old bitrate retry could never have worked |
| Batch ZIP when one item fails | **TESTED — fixed 2026-12-30** | the ZIP is now offered with the items that succeeded. At 0.5 MB with 2 of 5 failing: ZIP visible, 3 files, 395,114 B payload, feedback `3 of 5 ready. The rest failed — fix or remove them, then compress again.` |
| Unsupported files | **TESTED — message existed; made sticky 2026-12-30** | `Skipped t.pdf, anim.gif. Choose a supported video or a still PNG, JPEG or WebP under 48 MB.` in `#notice`, visible in both the all-skipped and mixed cases. It used to be wiped by any settings change; it now survives until Clear or the next drop |
| PDF, animated GIF, clipboard monitoring, Finder | **NOT PRESENT** | the picker accepts only `.png .jpg .jpeg .webp .mp4 .m4v .mov .webm .mkv` |
| Video needs a visible tab | **VERIFIED** | `MediaRecorder` on a real-time `captureStream()` |
| Cancel keeps finished files | **TESTED — fixed 2026-12-30** | the old code promised `Cancelled. Finished files are still available.` while hiding the ZIP. The ZIP now appears with whatever finished |

---

## 2. The native macOS app, actually run

**TESTED** on this Mac, headless, via `tests/check-batch.sh` — the app's own end-to-end test. It
drives the real binary with a scripted drop (`--script flow.json --realtime --frames 1800`) and a
**2,000,000-byte batch-total cap with resizing allowed**, then asserts three files came out and
their sum fits.

| Input | Bytes | Output | Bytes | Kept |
|---|---|---|---|---|
| `Book.pdf` (2 pages) | 2,352,504 | `Book.small.pdf` | 594,295 | PDF, 2 pages |
| `Photo.jpg` | 1,038,753 | `Photo.small.jpg` | 495,767 | JPEG, 1280×720, Exif |
| `Recording.mov` | 9,118,489 | `Recording.small.mp4` | 565,006 | MP4 |
| **Total** | **12,509,746** | | **1,655,068** | **82.8 % of the 2 MB cap** |

Result: `Verified 3 files totalling 1655068 bytes` — exit 0, tray reported `3 ready`.

UI cost on the same run, from the app's own instrumentation: 1800 frames in 30.17 s wall
(59.7 fps), GPU init 12.7 ms, first frame 10.05 ms, frame CPU mean 0.776 ms / p50 0.252 /
p95 3.705 / p99 5.362 ms, **over the 16.67 ms budget on 2 of 1799 frames**, 471 instances,
92 layout nodes, 203 glyphs.

The mixed batch also produced the same sizes during the build 12 capture. [Compress](https://apps.apple.com/us/app/compress-photos-video-pdf/id6848313324) documents shared limits for PDFs, photos and videos too.

## 3. Earlier Linux runs with different settings

This is the only competitor I actually installed and ran. CompressO is AGPL-3.0, bundles FFmpeg,
pngquant, gifski, jpegoptim and image-codecs, and ships real Linux and Windows builds.

The [matched-settings benchmark](benchmarks/README.md) supersedes the following exploratory runs. Their formats, quality policies or metadata differ. Keep these figures only as an archive of observed behavior.

<details>
<summary>Historical single runs, excluded from the comparison</summary>

### Uncapped runs

| | Ours (q84, format auto) | CompressO (Standard preset) |
|---|---|---|
| Wall time | 18.1 s | 14.8 s |
| `photo.jpg` | 92,378 | 51,138 |
| `bigphoto.jpg` | 271,552 | 149,124 |
| `graphic.png` | 31,184 | 22,076 |
| `clip.webm` | 1,408,107 | **2,759,214 — 46.7 % *larger* than the input** |
| `clip.mp4` | 2,688,603 | 1,097,322 |
| **Total out** | **4,491,824** | **4,078,874** |
| Files OK | 5/5 | 5/5 |

The presets differ. CompressO used quality 50, stripped metadata and retained the input format. RustyClipper used quality 84 and converted to WebP or WebM. Quality settings across encoders are not equivalent. With its larger-output safeguard off, CompressO wrote a WebM about 47% larger than its input.

### Same 1 MB cap on every file

| | Ours (per-file 1 MB) | CompressO (`targetSize` 1 MB) |
|---|---|---|
| Wall time | **18.1 s** | 43.5 s |
| `photo.jpg` | 92,378 | 190,890 |
| `bigphoto.jpg` | 271,552 | 563,644 |
| `graphic.png` | 31,184 | 35,619 |
| `clip.webm` | 866,249 | 907,679 |
| `clip.mp4` | 883,994 | 926,546 |
| **Total out** | **2,145,357** | 2,624,378 |
| All five under 1,000,000 B | **yes** | **yes** |

Summing the five recorded CompressO rows gives 2,624,378 bytes. The earlier summary understated that by 782 bytes. Both runs fit all five files. Output formats differed and no visual quality score was collected.

### The 0.5 MB case

| | Ours | CompressO |
|---|---|---|
| Per-file 0.5 MB, images | 3/3 under the cap | 3/3 under the cap |
| Per-file 0.5 MB, video | **2/2 under the cap** (476,015 B and 458,604 B, resizing on) | **cannot be expressed** — its video schema sets `targetSizeMB` minimum 1 |
| Batch-total cap | Supported | No equivalent in the tested CLI schema |

Only the browser run exercised a 0.5 MB video target. CompressO 4.3.0 required at least 1 MB in its video schema.

</details>

### CompressO capabilities, from its own JSON schema (VERIFIED)

- Media types: **video, image, audio only**. **No PDF** — **TESTED**: `compresso compress t.pdf` returns `{"code":"noMedia","message":"Not a supported format"}`.
- Compression modes: `quality` (1–100), `targetSize`, plus `lossless` for images and `none` for video.
- Has a **CLI** (`compresso compress/presets/contract/inspect/queue/history/watch/logs`) and an **MCP server** (`compresso mcp`). We now have both — see the native-app table above.
- Has **watch folders, a queue and a history**. We have the first two, not history.
- Its CLI is a **client of the GUI**: without the GUI process running it exits 4 with `CompressO was started, but it did not respond. Open CompressO once, then try again.`
- On this box: 4 CPU threads, no hardware encoders.

---

## 4. Outcomes to keep testing

- Mixed files under one cap, a separate maximum per file and a locked result.
- Original-based retries and refusal to export invalid batches.
- PNG pixel checks and verification of requested privacy edits.

## 5. Gaps

- The web client requires browser codecs, a visible tab during video recording and enough memory for the batch.
- Native WebP encoding currently depends on the build machine's static WebP libraries.
- Desktop ports need native clipboard, drag, tray and media adapters. See the [platform plan](platforms.md).
- CompressO offered history and an attempt picker. RustyClipper has no persistent compression history.

Fixed on 2026-12-30 — see §9:

- Video caps below ~1 MB used to fail in the browser edition.
- One failed item used to hide the whole batch ZIP.
- The skip warning for unsupported files used to be wiped by any settings change.
- Cancel used to promise finished files were available while hiding the ZIP.

## 6. Newly released things we had not tested (VERIFIED from primary sources, not installed)

| Tool | Version, date | Platforms | Licence | Offline | Target size | CLI |
|---|---|---|---|---|---|---|
| **FastCompressor** | 4.1.1, 2026-12-29 | macOS, Windows, Linux | closed; $29 lifetime, free 20 files/day | local, but accounts/OTP + crash reporting + analytics | yes | not found |
| **LocalDoc** | 1.6.2, 2026-12-30 | any browser | MIT | yes, fully | yes (PDF) | no |
| **FLIP** | 1.0.5, 2026-12-22 | Windows 10/11 x64 | GPL-3.0-only | local | video, audio | yes |
| **SageThumbs 2K** | 8.0.0, 2026-12-25 | Windows | NOASSERTION | yes | yes | `st2k batch --strict` |
| **ClarityPDF** | 0.2.1, 2026-12-09 | macOS, Windows, Linux | AGPL-3.0 | yes | no | no |

**FastCompressor is the one to worry about.** It is cross-platform and covers most of our list:
floating dropzone, menu bar, clipboard compression, folder watch, video trimmer, per-file
settings, target file size, JPEG XL. Its weaknesses are that it is closed and paid, and it is
not fully offline.

**LocalDoc** overlaps `web/index.html` directly — one HTML file, fully offline, and 1.6.2 added
exact byte-overage warnings, the same idea as our "189 KB over" line.

Already-known tools that moved: **Clop 3.8.12** (2026-12-28, crash fixes) and **Dinky 2.18.1**
(2026-12-28, now counts sizes Finder-style in decimal — which is what we already do).
**SqueezeBar** is still 2.0.0, **GetCompress** still 1.0.7, **Froshiki** still 1.8.1.

## 7. Upstream framework (`anomalyco/rune`)

- Public, MIT, default branch `dev`. **VERIFIED.**
- Our pin `2b3f0ea` is **2026-12-29T07:16:58Z** and is **not on any tag** — the repo has zero tags and zero releases. **VERIFIED.**
- `dev` is **94 commits ahead** as of 2026-12-30T07:05. **VERIFIED.**
- **No security advisories**, and no commit title matching security/CVE/overflow/traversal keywords. This is absence of evidence — titles only, not diffs.
- Metal / Apple-Silicon fixes after our pin that plausibly matter to us: second post-eviction Metal acquire, PipelineCache forwarding + Apple Silicon GPU test fixes, CoreMedia709 gamma for BT.709 video, mmap FontServices fonts, IME intermediate commits, fullscreen restore on the target monitor.
- `f45386f5` gates devtools behind the `tooling` feature — and we build with `--features tooling`.
- The `rune` on crates.io is a **different project** (rune-rs/rune, "The Rune Language"). anomalyco/rune is unpublished.

## 8. Open comparisons

Run the same corpus with matching container, dimensions, duration and audio requirements on the other products. Compare fidelity and failed attachments as well as output size.

## 9. What changed on 2026-12-30, and the measurement behind it

Four browser-edition defects were fixed. All numbers below are **TESTED** on `bc-linux`
(Chromium, headed on Xvfb, same five fixtures).

### Why the old video retry could never have worked

The old code retried a too-large WebM at a lower `videoBitsPerSecond`. Measured with a
throwaway instrumented copy of the page, on `clip.webm` (8.008 s, 1280×720) at a 500,000-byte cap:

| Requested `videoBitsPerSecond` | Output bytes |
|---|---|
| 309,062 | 671,254 |
| 165,753 | 632,700 |

Halving the requested bitrate shrank the output by 6 %. A separate probe over the same clip
confirmed it across a wider range:

| Canvas scale | Requested bitrate | Output bytes |
|---|---|---|
| 1.00 (1280×720) | 300,000 | 766,767 |
| 1.00 (1280×720) | 150,000 | 772,621 |
| 0.75 (960×540) | 150,000 | 373,369 |
| 0.50 (640×360) | 150,000 | 267,580 |
| 0.50 (640×360) | 80,000 | 262,430 |
| 0.35 (448×252) | 150,000 | 226,578 |
| 0.25 (320×180) | 150,000 | 218,470 |

So in Chromium's real-time VP9 path `videoBitsPerSecond` is effectively ignored, and
**resolution is the only usable lever** — which is also what the native app's bisection does
(`macos/MediaWorker.swift:674-722` combines quality *and* resize). There is also a floor around
218 KB for this 8 s clip, so no amount of shrinking gets below it.

### The replacement

`movie()` now takes a `scale`, draws the element into a canvas when `scale < 1`, and records
`canvas.captureStream()` for video plus the element's own audio tracks. Up to `MAX_TAKES = 3`
passes, each choosing the next scale from the measured overshoot
(`sqrt(0.85 * limit / measured) * scale`, capped at 0.9× per step), with a floor of scale 0.25
and a 240 px short side. It is gated on the **Allow resizing to fit** checkbox, which is why
that label no longer says "image".

### Results

| Case | Before | After |
|---|---|---|
| Per-file 0.5 MB, resizing on | both videos failed, no ZIP | **5/5**, `clip.webm` 476,015 B at 1012×570, `clip.mp4` 458,604 B at 1024×576, both VP9 + Opus, ZIP offered, 34.2 s |
| Per-file 0.5 MB, resizing off | `WebM still exceeds the limit. Raise the cap or trim your clip.` | `WebM is 679.8 KB at 1280×720. Allow resizing or raise the cap.` — one pass, 18.1 s, no wasted retries |
| Per-file 0.05 MB, resizing on | failed after 2 passes | `Cannot fit this clip in 50.0 KB. Smallest tried was 426×240 at 228.2 KB. Trim the clip or raise the cap.` — 34.3 s, bounded at 3 takes |
| Per-file 1 MB | 2,145,357 B, 5/5 | 2,158,363 B, 5/5 — unchanged within encoder variance |
| No cap at all | 4,491,824 B, 5/5 | 4,401,097 B, 5/5 — unchanged within encoder variance |

### The other three

- **Batch ZIP survives failures.** The download button is now driven by "something finished and
  nothing is still running" instead of "everything finished". At 0.5 MB with 2 of 5 failing:
  ZIP visible, 3 files, 395,114 B payload, `3 of 5 ready. The rest failed — fix or remove them,
  then compress again.` This also repairs Cancel, which promised `Finished files are still
  available.` while hiding the ZIP.
- **Skip warning is sticky.** `note()` now falls back to the last skip list, so changing quality
  or a cap no longer erases `Skipped t.pdf, anim.gif. …`. Clear and the next drop still reset it.
- **Correction to this document.** An earlier version of this file said unsupported files were
  "silently dropped". That was wrong: the message had always been rendered into `#notice`, and the
  test that reported it missing only ever read `#feedback`. The two are different elements.
