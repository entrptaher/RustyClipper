# RustyClipper: design document

Version 4.4, 2026-12-29. Draft for review. See the [current Mac build and offline browser edition](../README.md) for implemented behavior. Proposed engines, size goals and platform plans below are design history.

**Start here.** [Try the floating icon and multi-item tray](../README.md#try-it). Drag the icon to attach a checked set that passes its destination limits. Hold Option to move it. Turn off Auto-compress to stage a batch. Section 9 records the earlier single-item experiment.

We do **not** write encoders. We build our own app and engine around the best existing open-source encoders. All of them have a permissive licence, such as MIT, BSD or Apache-2.0. None is GPL or paid.

See the [platform plan](platforms.md) for current scope. The [original feature inventory](competitor-features.md) covers six competitors.

---

## 1. Summary

**RustyClipper is one engine and many thin apps.** The engine links the best open-source encoders into one binary. It decides which encoder and which setting give the smallest file at the necessary quality.

| Goal | How we get it |
|---|---|
| Most powerful | The best encoder for each format, with all formats in one engine |
| Smallest files | A quality search on each file and a race between formats |
| Best quality | A visual score decides, not a setting such as "75" |
| Small binary | Encoders are linked as libraries. Unused parts are removed. No web view. |
| All platforms | One Rust engine for macOS, Windows, Linux, command line and WebAssembly |

**The product rule:** clipboard in → clipboard out. File in → file out.

### What we build and what we reuse

| We build | We reuse |
|---|---|
| The app on each system: paste, drop, tray, result card | Images: `mozjpeg-rs`, `libimgquant`, `oxipng`, `libwebp`, `libaom`, `jixel`, `heifer` |
| The engine: detection, quality search, format race, checks | Video: `zvidlib` with system hardware, SVT-AV1. No FFmpeg. |
| Pipelines, automation, MCP server | PDF: `gema-compress` |
| File safety and the clipboard rules | The visual score: `fast-ssim2` |

### Where the advantage comes from

Clop and GetCompress use strong encoders too. The same encoder gives the same file, so the encoder alone does not make us better. Our advantage is in these four points:

1. The correct encoder and setting for **each file**.
2. No separate tool processes and no temporary files between steps.
3. A smaller app than Clop or Smol, with more formats than Dinky or SqueezeBar.
4. The complete paste and drop flow on three systems.

---

## 2. Evidence

| Source | What it gives |
|---|---|
| Source of Clop 3.5.0, SqueezeBar 2.0.0 (Mac and Windows), Dinky 2.18.0 and the GetCompress extensions | Engines and interactions |
| Bundles of Clop, Dinky and SqueezeBar for Mac, measured but not run | App sizes |
| One encoder comparison: Apple M4, 8 photos and 6 screenshots | Section 5.1 |
| Package and repository page of each library, December 2026 | Licences and author claims in section 5.3 |
| Web search of public documentation, December 2026 | Platform facts in section 7 |

I did not run a competitor app. All targets are goals until we measure them.

---

## 3. How we rival each competitor

| Competitor | Its strongest point | Its weak point | Our answer |
|---|---|---|---|
| **Clop** | Clipboard automation, pipelines, many codecs | 159 MB, Mac only, starts many separate tools | Same automation, linked encoders, 3 systems |
| **GetCompress** | Mac, Windows and Linux, trim, extensions | Starts separate tools. A web view interface. | One process, native interface, sandboxed plugins |
| **Smol** | Neural mode protects faces and text, 50 languages | 403 MB (vendor value), Mac only, no floating drop zone | Quality search with an extra check for text |
| **SqueezeBar** | Shake to call the drop zone, small Mac app | On the Mac it has only Apple encoders. The Windows build bundles FFmpeg. | Same interaction, stronger encoders |
| **Dinky** | Photo or graphic detection, target size, OCR | Apple silicon only. By default, PDF pages become pictures. | Better detection, PDF text always stays |
| **Froshiki** | 8.9 MB, one slider, reads very old formats | No documented automation | One quality choice, full automation |

### Open-source rivals

Two more apps are important, because their code is under the MIT licence. We can read it and reuse parts with their notice.

| App | What it has | What we do better |
|---|---|---|
| [Feather](https://github.com/FirasLatrech/feather) (MIT, Mac) | Video, images, GIF, PDF, watched folders, command line, MCP | It downloads FFmpeg and uses Ghostscript. We need neither. |
| [Compressions](https://github.com/Ismael-Barajas/compressions) (MIT app code; Mac, Windows, Linux) | Video, images, audio, PDF | It bundles FFmpeg and Ghostscript. We have a quality search and the clipboard flow. |

**Where a competitor stays ahead:** Smol converts Office files and fonts, which we do not. Froshiki, SqueezeBar and Dinky can stay smaller than us, because they contain fewer encoders.

---

## 4. Targets

| Metric | Competitors | RustyClipper target |
|---|---|---|
| Mac app, installed | Froshiki 8.9 (vendor), SqueezeBar 11, Dinky 16, Clop 159, Smol 403 MB (vendor) | **≤ 15 MB** |
| Windows and Linux app | Not measured | ≤ 18 MB |
| WebAssembly, PNG and JPEG | None has one | ≤ 300 KB compressed download |
| Memory, idle | Not measured | ≤ 30 MB |
| Screenshot (2.5 MP), copy to ready | Not measured | ≤ 500 ms |
| Photo (12 MP), quick level | Not measured | ≤ 800 ms on 8 cores |

**Why the size is realistic:** a test program with `mozjpeg`, `libwebp`, `libimagequant`, `oxipng`, `rav1e` and a scorer was 4.6 MB. A program with `libaom` was 6.3 MB. We did not optimize them for size.

**We are not the smallest app and also the most powerful app.** The honest claim is: the smallest app that has **all** these encoders.

**Rules that keep it small:**
- Link encoders as libraries, not as separate programs. Clop ships at least 10 tools.
- Remove decoders, encoders and options that we do not use.
- Use the system video encoder and decoder on macOS and Windows where possible.
- Do not include FFmpeg.
- Put large items, such as an upscale model, in optional downloads.
- The build fails if the app is larger than its target.

---

## 5. The engine

### 5.1 What the measurements say

Size at equal visual quality, against `mozjpeg` at SSIMULACRA2 score 70. A lower value is better.

| Encoder | Photos | Screenshots | Time, 12.6 MP |
|---|---|---|---|
| Apple JPEG | +11% | +39% | 0.09 s |
| `mozjpeg` | 0% | 0% | 1.47 s |
| `jpegli` | 0% | +7% | 0.28 s |
| WebP, lossy | −4% | −32% (5 of 6) | 2.06 s |
| Apple HEIC | −6% | −40% (4 of 6) | 0.06 s |
| Apple AVIF | −8% | −45% | 0.73 s |
| `libaom` AVIF, speed 8 | −20% | −47% (4 of 6) | 0.55 s |
| `libaom` AVIF, speed 6 | −25% | −51% (3 of 6) | 1.24 s |

Conclusions:
1. **`libaom` is the best choice for AVIF.** At speed 8 it was smaller and faster than Apple's encoder.
2. **Two JPEG encoders are useful.** `jpegli` is 5 times faster at equal photo size. `mozjpeg` is better for screenshots at this score.
3. **A fixed setting is not a fixed quality.** Apple AVIF at setting 0.5 scored from 54 to 75 on the 14 images.
4. **PNG has a large potential.** A reduction to 256 colours made screenshots 71% to 81% smaller, with scores from 77 to 79. This test used the GPL library. We replace it with `libimgquant`.

### 5.2 How the engine selects the result

1. **Detect.** Find the file type and the content: photo, graphic or mixed.
2. **Protect.** Find HDR, transparency, animation, colour profile and signatures. Remove formats that cannot keep them.
3. **Select candidates.** The compatibility mode limits the formats.
4. **Search.** For each candidate, encode, decode, score and adjust the setting. Use 4 encodes maximum at the quick level.
5. **Race.** Stop a candidate when it clearly loses.
6. **Verify.** Open the smallest result that passes and check it.
7. **Return.** If the saving is less than 3%, keep the original.

**Two levels of effort:**
- **Quick:** for the clipboard, because you can paste at any time.
- **Deep:** for files. You get the quick result at once. The app then replaces its **own result** with a smaller one.

**Existing JPEG files:** first use lossless optimization, if the selected JPEG library supports it. Encode again with loss only if it saves much more. This prevents a second quality loss.

| Level | Photo score | Graphic score | Use |
|---|---|---|---|
| Identical | Lossless | Lossless | Archive, design files |
| High | 80 | 85 | Portfolio, print |
| **Balanced** | 70 | 75 | Default |
| Small | 58 | 70 | Chat, web |

These are first values. We adjust them by eye. A score can be wrong for small text, so graphics also get a check of sharp edges.

### 5.3 Encoders

**Licence rule:** only permissive licences: MIT, BSD, Apache-2.0 and similar. No GPL, LGPL or AGPL. No paid library.

"Start with" is the choice for the first version. "Test against" can replace it, if it wins our own test.

| Part | Start with | Licence | Test against | Licence |
|---|---|---|---|---|
| JPEG | `mozjpeg-rs` | BSD-3 | `jpegli` (C++) | BSD-3 |
| PNG, lossless | `oxipng` | MIT | **`lastpng`** | MIT |
| PNG, 256 colours | **`libimgquant`** | BSD-2 | `quantette` | MIT / Apache-2.0 |
| GIF | `gif` + `libimgquant` | MIT / Apache-2.0, BSD-2 | `rusty_gif` | MIT / Apache-2.0 |
| WebP | `libwebp` | BSD-3 | **`webp-turbo`** | MIT / Apache-2.0 and BSD-3 |
| AVIF | `libaom` + `libavif` | BSD-2 | **`avif-turbo`** | BSD-2 and BSD-3 |
| JPEG XL | `jixel` | BSD-3 / Apache-2.0 | `libjxl` | BSD-3 |
| HEIC | **`heifer`** | MIT / Apache-2.0 | System encoder | – |
| Video files, H.264, HEVC | **`zvidlib`** | MIT | `openh264` for H.264 | BSD-2 |
| AV1 video, small files | SVT-AV1 | BSD-3 Clear | `rav1e` | BSD-2 |
| Opus audio | `opus-pure` | BSD-3 | `rusty-opus` | BSD-3 |
| AAC audio | `zvidlib` | MIT | System encoder | – |
| PDF | **`gema-compress`** | MIT / Apache-2.0 | `picamatl` | MIT / Apache-2.0 |
| PDF scans | `jbig2enc-rust` | MIT and Apache-2.0 | – | |
| SVG | `oxvg` | MIT | – | |
| Quality score | `fast-ssim2` | BSD and MIT | `ssimulacra2` | BSD-2 |

**Why the bold libraries are important.** These results come from their authors. We did not repeat them.

| Library | Claim of the author | What it gives us |
|---|---|---|
| `libimgquant` | Better scores and 9% to 12% smaller files than the GPL library of `pngquant` | No GPL for the best PNG screenshots |
| `lastpng` | Same size as OxiPNG with Zopfli, but 22 times faster | Deep PNG compression in a short time |
| `avif-turbo` | Same size as `libaom` at speed 6. At slower settings, `libaom` is 2% to 5% smaller. | AVIF without C code, also for the browser |
| `webp-turbo` | The same bytes as `libwebp` 1.6.0 | WebP without C code |
| `heifer` | 6.5% smaller than `x265` `slow` at equal SSIM (0.4% on photos) | HEIC on **all** systems and in the browser |
| `zvidlib` | Reads and writes MP4 and WebM with system hardware, or its own Rust codecs | **No FFmpeg** on any system or in the browser |
| `gema-compress` | PDF compression without Ghostscript, 0.74 MB as compressed WebAssembly | PDF on all systems and in the browser |

**Caution:** some of these libraries are new. `webp-turbo` and `avif-turbo` were first published on 2026-12-25. Their first versions need our tests before we use them. For this reason, WebP and AVIF start with the proven C libraries.

**Do not use these.** Their licences break the rule:

| Library | Licence |
|---|---|
| `zenjpeg`, `jpegli-rs`, `jxl-encoder`, `zenravif`, `zenav1-svt`, `zenav1-aom-encode` | AGPL-3.0 (most also have a paid option) |
| `gifski`, Hyper Compress (BentoPDF) | AGPL-3.0 |
| `imagequant` 4 | GPL-3.0 or paid |
| `x264`, `x265`, `gifsicle`, `still265` | GPL |
| FFmpeg, `libheif` | LGPL at minimum |
| `ferrite-aac` | FDK-AAC licence, which has special conditions |

The build checks the licence of every dependency and fails for a licence that is not permitted. This is necessary, because a library can change its licence in a new version.

### 5.4 Video

| System | Quick | Small files |
|---|---|---|
| macOS | `zvidlib` with VideoToolbox: H.264, HEVC | SVT-AV1 |
| Windows | `zvidlib` with Media Foundation: H.264, HEVC | SVT-AV1 |
| Linux | `zvidlib` Rust encoders. Hardware through VA-API later. | SVT-AV1 |
| Browser | `zvidlib` with WebCodecs, then its Rust encoders | Same |

**Weak point:** the `zvidlib` page documents no hardware encoder for Linux. Its Rust H.264 encoder has fewer tools than `x264`. Thus, SVT-AV1 gives the smallest video files on Linux.

For video, the quality search uses three short samples. It adjusts the setting and then encodes the full file one time. The audio is copied if it is already small.

**Fit under a size:**

```
video_bits_per_second = (limit_bytes × 0.97 × 8 / seconds) − audio_bits_per_second
bits_per_pixel        = video_bits_per_second / (width × height × fps)
```

If `bits_per_pixel` is too low for the codec, reduce the resolution one step. Dinky uses 0.02 for HEVC and 0.03 for H.264. If the file is too large, correct the bitrate and encode again, two times maximum.

### 5.5 PDF and Office files

1. Reduce images that have more DPI than the page needs.
2. Encode them again with our JPEG path, or with JBIG2 for black-and-white scans.
3. Remove unused objects and compress the structure with `gema-compress`.
4. Verify the page count and the text. If they differ, delete the result.

Text, links and forms always stay. Signed or encrypted PDFs do not change.

**Office files** (`docx`, `pptx`, `xlsx`) are ZIP files with images. We compress the images inside and write the ZIP again.

---

## 6. Architecture

The diagram shows the platform-specific option. The [first prototype](#first-prototype) explores a shared Rust desktop UI with Rune in place of the three desktop shells. Either way, the engine stays independent of the UI so the CLI and WebAssembly build can use it directly.

```
┌──────────────────────── Rust engine (ours) ────────────────────────┐
│ detect → protect → search → race → verify    pipelines · job queue │
├───────────── linked libraries, permissive licences ────────────────┤
│ mozjpeg-rs libimgquant oxipng libwebp libaom jixel heifer          │
│ zvidlib SVT-AV1 opus-pure gema-compress oxvg fast-ssim2            │
└──────┬──────────────┬──────────────┬─────────────┬────────────┬────┘
    C interface      direct        direct        direct        wasm
       │              │              │             │            │
   macOS app     Windows app     Linux app    Command line   Web app
   Swift,        Win32,          GTK 4        HTTP API       npm package
   AppKit        Direct2D                     MCP server
```

**Why Rust:** it compiles to all targets, needs no runtime, and links C libraries directly. Most of the selected libraries are already Rust. Only `libwebp`, `libaom` and SVT-AV1 are C.

| Part | Content |
|---|---|
| `engine` | Detection, search, race, checks. The only public interface. |
| `codecs` | One small adapter for each encoder. A build option can remove each one. |
| `media` | Video through `zvidlib` and SVT-AV1 |
| `documents` | PDF and Office files |
| `app` | Jobs, history, settings, clipboard rules, pipelines. Shared by the 3 desktop apps. |
| `shells` | macOS, Windows, Linux, command line, web |

```rust
pub struct Request<'a> {
    pub input: Input<'a>,          // bytes or a file
    pub goal: Goal,                // Score(70.0) | MaxBytes(10_000_000) | Lossless
    pub allow: FormatSet,          // compatibility mode
    pub effort: Effort,            // Quick | Deep
    pub edits: &'a [Edit],         // resize, crop, trim, remove metadata
}
pub fn compress(r: Request, progress: &dyn Progress) -> Result<Output, Error>;

trait Encoder {                    // one adapter for each library
    fn encode(&self, image: &Image, quality: f32, effort: Effort) -> Result<Vec<u8>, Error>;
}
```

The `Encoder` interface lets us replace a library without a change in the app.

**Native interface:** the app has a tray icon, a drop zone, a result card, a compare view and settings. Native shells keep it small and quick. All logic is in the shared `app` part.

**Security:** C libraries read unknown files, so a damaged file can cause a crash. The app decodes and encodes in a separate worker process with few permissions.

---

## 7. Platforms

| | macOS 15+ | Windows 10+ | Linux |
|---|---|---|---|
| CPU | Apple silicon, then Intel | x64, ARM64 | x64, ARM64 |
| Tray | Menu bar | Notification area | StatusNotifierItem. GNOME can need an extension. |
| Clipboard change | Read `changeCount` every 0.5 s | `AddClipboardFormatListener` event | X11: XFixes event. Wayland: `ext-data-control-v1` |
| Drop zone during a drag | Yes, from the drag pasteboard | **Test necessary** | X11: yes. Wayland: **no** |
| Shake | Yes | Yes | X11 only |
| File manager action | Finder | Explorer menu | Nautilus and Dolphin |
| Package | Notarized DMG | Signed installer and portable `.exe` | AppImage, Flatpak, `.deb`, `.rpm` |

**Known limits:**
- **macOS:** Apple announced a permission question for apps that read the clipboard without a user action. Reports disagree about its status in macOS 26. Test this first.
- **Windows:** I know no public function that reports a file drag in another app. The SqueezeBar Windows source contains no global mouse hook. The alternatives are the shake gesture, a shortcut and a small always-visible target.
- **Wayland:** an app cannot see a drag in another app. We use a drop window, a shortcut and the file manager action.
- **GNOME on Wayland:** one source lists clipboard support in Mutter 49.2, but older reports say the opposite. Test this first.

### WebAssembly

- **Web app:** files stay on the computer. Drop, paste, copy and download work in the browser.
- **npm package:** the same engine for web pages, Node.js and build tools.
- **Load on demand:** a page downloads only the necessary encoder.
- **SIMD:** use standard 128-bit SIMD. Relaxed SIMD is not reliable in Safari yet.
- **Threads:** use them if the web server sends the necessary isolation headers. If not, use one thread.
- **Memory:** Safari does not support 64-bit memory. Very large images are processed in tiles.
- **Limit:** a web page cannot watch the clipboard in the background or stay in the tray.

---

## 8. Product behaviour

### 8.1 Paste and drop

| You give | You get |
|---|---|
| Copied screenshot | Smaller image on the clipboard |
| Copied image or video file | Smaller file on the clipboard |
| Several copied files | The same number of files |
| Dropped file | New file next to the original, ready to drag out |
| Dropped folder | A summary and one result for each file |
| Text or a password | Nothing changes |

1. Before the app writes to the clipboard, it checks that you did not copy something else.
2. During a video job, the original stays on the clipboard. The tray icon shows progress and then a check mark.
3. The app skips clipboard data that is marked as private or temporary. It also skips ignored apps.

### 8.2 Two controls

| Control | Values |
|---|---|
| Quality | Identical, High, **Balanced**, Small, or a maximum size |
| Compatibility | **Works everywhere** (PNG, JPEG, GIF, H.264), **Modern web** (adds WebP and AVIF), **Smallest** (all formats) |

Expert settings exist in one separate panel and in the command line tool.

### 8.3 Features by stage

| Stage | Features |
|---|---|
| **Core** | Paste, drop, shake, shortcut, result card, compare, undo, fit under a size, metadata removal, batch, folders |
| **Automation** | Watched folders, pipelines, presets, file manager actions, command line, HTTP API, MCP server, Shortcuts |
| **Editing** | Resize, crop, trim, remove audio, frame rate, speed, watermark, video to GIF |
| **Documents** | PDF, Office files, OCR where the system has it |
| **Optional download** | Upscale model, plugins |
| **Out** | Office and font conversion, file sharing service, cloud account |

### 8.4 File safety on every system

1. Never change the original. Replacement is a separate choice, and it keeps a backup.
2. Write a hidden partial file on the same drive. Then rename it in one step.
3. Open and check each result before the rename.
4. Keep the original if the saving is less than 3%, except for a requested format change.
5. Keep colour profile, rotation, HDR, animation, audio tracks and subtitles. If this is not possible, do not change the file, or show a notice.
6. Process each file in a separate worker process with few permissions. A damaged file cannot stop the app.

### 8.5 Privacy

All work is on the device. There is no account and no analytics. The HTTP API accepts only the local computer, with a token and `Host` and `Origin` checks.

---

## 9. Plan

### First prototype

**Can someone shrink a screenshot and paste it into another app without losing a newer copy?** Start on macOS with one menu bar item, one small panel and one lossless PNG operation. Open the panel on demand. Leave background monitoring, automatic drag detection, video and settings for later.

Use a pinned revision of [Rune](https://github.com/anomalyco/rune) for this trial. Its [desktop integration guide](https://github.com/anomalyco/rune/blob/dev/ELECTRON.md) lists tray items, clipboard images and files, drops and outbound drags. [Blood UI](https://github.com/anomalyco/blood/blob/dev/pkg/ui/README.md) can draw the panel, but its desktop package reports file and PNG clipboard operations as unsupported on Linux. [Pora.UI](https://github.com/Porabuild/BloodHeroUI) lists bindings for both. Start with plain Rune and try Pora.UI on the same panel only after measuring the baseline and checking dependency licences.

| Action | Expected result |
|---|---|
| Open the panel | It shows “Drop a PNG or press ⌘V”. |
| Paste a PNG screenshot | Run [oxipng](https://github.com/oxipng/oxipng) off the UI thread. Verify the pixels, transparency and colour profile. Put the smaller PNG back on the clipboard only if the clipboard is unchanged. |
| Copy something else during compression | Leave the new clipboard contents alone. Offer **Copy result** on the panel. Do the same if the app cannot verify the clipboard revision. |
| Drop a PNG file | Save a new file next to the original without overwriting anything. Show the before and after sizes and let the user drag the new file out. Leave the clipboard alone. |
| Save less than 3%, or fail verification | Keep the input untouched. Distinguish “Already optimized” from a failed check. |

**First check.** Read the encoded PNG back from the clipboard and compare it byte for byte with the worker output. Then paste into a second app and inspect what it received. A visually identical image can lose the size saving if anything re-encodes it. If Rune only passes decoded pixels, test a small platform adapter for the original PNG bytes. Always offer a file for destinations that re-encode pasted images.

**Decision.** Measure installed release size, idle memory with the panel closed and time from paste to ready against section 4. Test the same two paths on Windows and Linux before committing to a shared UI. Keep the worker independent if a platform needs its own shell.

#### First macOS build, 2026-12-29

- The locally signed Apple silicon bundle totals 10,520,075 bytes including the icon. The 360 × 274 panel launched successfully. One sample with the panel open showed 88,672 KiB of resident memory. Closed-panel memory remains unmeasured.
- A scripted drop of a 720 × 548 panel screenshot produced a 22,532-byte sibling from a 28,877-byte original. A second, 1800 × 1370 rendering went from 78,649 to 67,500 bytes in 0.35 seconds with the bundled worker. Core Graphics rendered both pairs identically. These measurements cover two renderings of the same interface. Clipboard transfer time and performance on other content remain open.
- A private macOS pasteboard preserved the compressed bytes and rejected a stale write. Check paste into real destination apps and physical drag-out separately. The first build required a PNG clipboard representation. The current tray also accepts copied Finder selections and clipboard TIFF screenshots.

### Broader rollout

| Step | Content | Complete when |
|---|---|---|
| 0 | Platform tests: macOS clipboard permission, Windows drag, GNOME clipboard. Encoder tests: each pair in section 5.3. | Section 7 has no open question, and the encoder list is final |
| 1 | Engine with PNG, JPEG, WebP and AVIF. Quality search. Command line tool. | No result is larger than the source or below its score |
| 2 | **Mac app:** paste, drop, result card, video through the system | The product rule works for images and videos |
| 3 | **Windows app** and SVT-AV1 | Same test set passes |
| 4 | **Linux app** and the WebAssembly web app | Same test set passes |
| 5 | Watched folders, pipelines, MCP, HTTP API, Shortcuts | Each has tests |
| 6 | PDF and Office files, JPEG XL, GIF | PDF text is identical on the test set |
| 7 | Crop, trim, speed, watermark, upscale download, plugins | Each has tests |

**Proof that we rival them:** after step 2, compress the same test set with each competitor and with RustyClipper. Compare size, score and time. We publish a claim only if the numbers support it.

**Test set:** screenshots, small text, gradients, transparency, photos, HDR, animation, screen recordings, old phone videos, scans, damaged files.

---

## 10. Risks

| Risk | Response |
|---|---|
| A new library is weaker or less stable than its author says | Our own test before use. The older library stays available behind the same interface. |
| A small project stops | We keep a copy of the source. Its licence permits this. |
| A library contains code copied from a GPL project | Check its origin before use, mostly for HEVC and H.264 encoders |
| The app becomes too large | Replace `libaom` with `avif-turbo`. Make SVT-AV1 an optional download. |
| The quality search is slow | Score only the most detailed crops. Use 2 encodes for the clipboard. |
| A library has a security defect | Worker process, quick updates, fixed library versions |
| Three native apps are too much work | Finish one app before the next |
| Some libraries do not work well in WebAssembly | Squoosh from Google is a public example of image encoders in a browser. Start with PNG, JPEG and WebP. |
| Patents | See below |

**Patents.** This is not legal advice.
- H.264: many patents expired, but not all, and licence fees can still apply.
- AV1: patent pools also claim fees for it.
- HEVC and HEIC: a permissive code licence does not include the patents. Use the system encoder where it exists. Make the Rust encoder a build option.

**Licences.** Get legal advice before a paid release.
- Show the licence text of each library in the app.
- Do not copy code from Clop or SqueezeBar (GPLv3) or the GetCompress extensions (AGPL-3.0). Dinky and Feather are MIT, so reuse is permitted with their notice.

---

## 11. Decisions

**Decided:** only permissive libraries. No GPL and no paid library. The app itself can thus be open, closed, free or paid.

| # | Open question | Default in this design | Alternative |
|---|---|---|---|
| D1 | First desktop system | Mac, then Windows, then Linux | Windows first: more users, but the drag detection is not proven |
| D2 | Very old formats such as WMV, FLV and RealMedia | Out, because they need FFmpeg | None with a permissive licence is known |

---

## Sources

- Linux clipboard: <https://wayland.app/protocols/ext-data-control-v1>, <https://gitlab.gnome.org/GNOME/mutter/-/issues/524>
- macOS clipboard permission: <https://mjtsai.com/blog/2025/05/12/pasteboard-privacy-preview-in-macos-15-4>
- WebCodecs: <https://caniuse.com/webcodecs>, <https://developer.mozilla.org/en-US/docs/Web/API/WebCodecs_API/Codec_selection>
- Windows video: <https://learn.microsoft.com/en-us/windows-hardware/drivers/display/video-encoding-d3d12>, <https://learn.microsoft.com/windows-hardware/drivers/display/video-encoding-d3d12-av1>
- AVIF tuning: <https://aomedia.org/blog%20posts/Libaom-3_12_0-Now-Available-from-Codec-Working-Group/>
- JPEG XL: <https://developer.chrome.com/blog/jpeg-xl-in-chrome>, <https://www.neowin.net/news/google-chrome-155-brings-support-for-jpeg-xl-jxl>
- WebAssembly: <https://caniuse.com/wf-wasm-simd-relaxed>, <https://caniuse.com/wf-wasm-memory64>
- Patents: <https://meta.wikimedia.org/wiki/Have_the_patents_for_H.264_MPEG-4_AVC_expired_yet%3F>, <https://www.streamingmedia.com/Articles/Editorial/Featured-Articles/The-State-of-Streaming-Codecs-2026-173838.aspx>
- Libraries: <https://github.com/kiwina/libimgquant>, <https://github.com/homm/lastpng>, <https://github.com/scryer-media/avif-turbo>, <https://github.com/scryer-media/webp-turbo>, <https://github.com/HarpeLm/Heifer>, <https://github.com/lsegal/zvidlib>, <https://github.com/p4ranoic0/gemapdf>, <https://github.com/awxkee/jixel>
- Licences: the <https://crates.io> page of each library
- SVT-AV1 still image mode: <https://aomedia.org/blog%20posts/SVT-AV1-4_0-Boasts-Major-API-Updates/>
- Encoders in the browser: <https://github.com/GoogleChromeLabs/squoosh>
