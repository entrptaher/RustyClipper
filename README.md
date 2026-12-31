<p align="center"><img src="assets/rustyclipper.svg" width="96" height="96" alt=""></p>
<h1 align="center">RustyClipper</h1>
<p align="center"><strong>Drop files. Compress locally. Drag them into your draft.</strong></p>

RustyClipper starts in **Smart** mode with **No limit**. Drop images, videos, audio or PDFs and let the tray find smaller copies. Originals stay on your Mac. Add a size limit only when a destination requires one.

<p align="center">
  <a href="assets/media/rustyclipper.mp4"><img src="assets/media/demo.gif" width="720" alt="Three files shrink from 12.51 MB to 1.66 MB under a 2 MB total limit."></a>
</p>

<p align="center">
  <a href="assets/media/rustyclipper.mp4">Watch with Bella · 23.8s</a> ·
  <a href="assets/media/hover.mp4">Fold animation</a> ·
  <a href="docs/comparison.md">Compare workflows</a> ·
  <a href="docs/platforms.md">Platform plan</a>
</p>

**12.51 MB in → 1.66 MB out.** Copy a PDF, a video and a photo or let RustyClipper pick up new files in a watched folder. Compression happens on your Mac. Your originals stay where they were. Select the results and drag the floating icon into a draft.

The build 12 demo uses a 2 MB combined limit and a 666,666-byte limit per file. An animated drag connects two offscreen captures using the same files. The sailboat examples show how to share seven seconds of a longer clip without sound and send a photo without its GPS coordinates.

[English captions](assets/media/rustyclipper.vtt) · [Matched WebP comparison](docs/benchmarks/README.md)

## Choose a starting point

| I want to… | Start here |
|---|---|
| Compress photos and short clips without installing anything | Download the [web directory](web) and open [index.html](web/index.html) in a browser. |
| Collect clipboard items, handle PDFs or drag results into chat | [Build the macOS app](#build-test-and-distribute) and open the tray. |
| Use a phone, tablet, Windows or Linux computer | Use the [browser edition](#browser-edition). The [platform plan](docs/platforms.md) lists device checks and native ports still to do. |
| Fit files from a script or an agent | Use [the CLI or MCP](#command-line-and-mcp) from the Mac bundle. |

## Try it

On macOS, [build the app](#build-test-and-distribute) and open `target/RustyClipper.app`. Click the folded page to see the tray. Drop files or folders onto it, the panel or the menu bar icon. Use **+** or ⌘O to browse. Paste with ⌘V.

<p align="center"><img src="assets/media/drop-zone.png" width="42%" alt="Choose files or paste into the empty tray."> &nbsp; <img src="assets/media/ready.png" width="42%" alt="Three checked outputs fit the batch limit."></p>

### Choosing a mode

- **Smart** checks a decoded sample of supported still-image exports against the source at the export dimensions. It can try another quality level to save bytes or protect detail. A sample can miss fine detail. Use Space to compare important results.
- **Lossless** optimizes PNGs and checks the decoded pixels. It keeps other formats unchanged, including their metadata. Incompatible edits or an impossible cap produce an error.
- **Aggressive** favors smaller files and can sacrifice detail.

Smart uses clip duration, dimensions, frame rate, source bitrate and audio to estimate a reasonable video budget. For extreme requests it suggests a larger file or a shorter clip. The estimate cannot guarantee a particular visual result. Outputs flagged for review stay out of automatic clipboard replacement. [Media checks](tests/check-smart-media.sh)

Existing desktop High and Balanced preferences migrate to Smart. Smaller becomes Aggressive. Saved limits remain in effect.

The folded page flexes when you hover or drag. During compression each active row displays a progress ring. Once processing stops, the bar shows the share of your size limit used. Disable **Animations** under **General** or use macOS Reduce Motion for a still icon.

On first launch, RustyClipper copies your existing preferences and presets from the previous app. If recovery was enabled, it also imports the saved list of pending files. The original data stays in place. Because the macOS app identifier changed, check **Open at login** in **Settings → General** if you used it before.

1. **Choose what leaves the tray.** A new explicit batch becomes the selection. Earlier results remain available. Background clipboard and watched-folder arrivals start unchecked. Click a checkbox or filename to include or exclude it. ⌘A toggles the selection.
2. **Optionally set a size limit.** Click **No limit**. Choose **Whole selection** or **Each file**, then select Chat (10 MB), Email (20 MB) or Upload (100 MB). These are examples. **Custom…** or ⌘F opens the editor for exact limits, including both caps together. You can restrict count and extensions, reserve headroom, protect the original resolution or allow resizing. The panel supports decimal MB and binary MiB. To apply changes to the selection, use **…** beside **Save** in Limits or Export.
3. **Compress.** Auto-compress starts on. Turn it off to stage files. Click **Smart** to choose a mode for new files and checked, unlocked waiting items. **Compress** or Return starts only the checked waiting items. Copies added during that run stay queued.
4. **Check the result.** Click a thumbnail or press Space to compare. Each row has a **…** menu for edits, retry from the original, undo, priority, reordering, pinning, size locking, copying as a file and Save As. ⌘S saves a new copy without replacing an existing file.
5. **Drag to chat.** A check means the selection passed the current size, count and format checks. Drag the icon or use the tray’s **Drag to chat** control. The set freezes on mouse-down. A partial batch shows how many are ready and offers a separate **Drag N now** action. Drag a single result to use just that file. A successful drop deselects unpinned items. Cancellation keeps the selection. Always check the receiving draft. An accepted file drag cannot prove an upload completed.

Drag the floating icon to move it when nothing is selected. With files selected, hold ⌥ while dragging to move the icon without attaching them. Drag the title in the tray or settings to move the open window.

The yellow button or ⌘M shrinks RustyClipper to the floating icon. Click the icon to return, including to unfinished settings. From the tray, Esc or a click on the small icon beside the title also works. The red button or ⌘W hides the window and keeps jobs running. Hover over the floating icon to reveal its **×**. Click the menu bar icon to hide or restore the same view. Right-click it for more options. ⌘⇧U opens the full tray when the global shortcut is enabled. ⌘Q quits RustyClipper.

**Cancel** stops one job. **Cancel all** or ⌘. stops active and waiting jobs. The trash button clears unpinned rows. ⌘Z restores the most recent removed results. Saved files remain on disk.

## Size and quality

The first pass uses each item's saved settings. Combined fitting leaves locked files unchanged, preserves smaller files where possible, and assigns the remaining bytes to larger items. Retries start from the original and measure actual output bytes. If the constraints cannot be met, raise the cap, allow resize, trim or change the selection. A combined limit applies to file bytes, not email encoding, ZIP overhead or a service's private rules.

| Input | Local processing |
|---|---|
| Static PNG | Lossless optimization with decoded sample and colour checks. Resizing, conversion and metadata removal are explicit exceptions. |
| JPEG, HEIC/HEIF, WebP, AVIF, TIFF, BMP | Automatic selection or explicit JPEG, PNG, HEIC, WebP and AVIF. Smart quality detects graphics. Support varies by system encoder. |
| GIF and animated WebP | Frame-aware conversion with timing checks and bounded dimensions. WebP requires the linked library. |
| SVG | Self-contained graphics can be rasterized. Linked or unsafe content is refused. This does not minify vector code. |
| MP4, MOV, M4V | Trim, mute, set resolution and export MP4. Checks include duration, aspect ratio and audio. HDR, multiple tracks and unsupported content can be refused. WebM and MKV import require compatible system decoders and may fail. |
| WAV, M4A, AAC, MP3, FLAC, AIFF, CAF | Native M4A audio export when decodable. |
| PDF | Recompress embedded images, optionally request OCR, and check text, page geometry, annotations and links. Encrypted documents, forms and signed documents can be refused. |

Smaller files normally appear beside originals as `name.small.ext`. Collisions get numbered names. A destination can use a custom output folder or temporary files. Savings below 3% normally keep the source. Explicit conversion, privacy changes, edits or crossing a hard size limit can override that rule. Some exports are lossy. Inspect important files and keep your originals. Removing location and author tags does not redact visible content or guarantee removal of every kind of metadata.

## Clipboard, automation and retention

- Use the sliders or ⌘, for Settings. All four sections share one draft. **Save** commits changes and **Cancel** discards them. **General** includes notifications, motion, the keyboard shortcut, screen position and **Open at login**. Starting RustyClipper when you sign in is opt-in and may require approval in System Settings.
- Manage named presets under **Limits**, configure formats and output under **Export**, and set up the watched folder, recovery, clipboard rules and share retention under **Automation**.
- **Collect clipboard** starts off. It gathers supported new images, PDFs and file references. It skips text and private pasteboard markers. Exclusions use the frontmost app's name or bundle ID, which may differ from the clipboard owner. Closely spaced copies can be missed. Pause for 15 minutes from the menu.
- Background collection leaves the board unchanged unless you explicitly allow replacement for extensions. Manual paste can copy back a completed smaller batch. A changed clipboard or partial batch prevents automatic replacement. ⌘C copies the selection. Use **Copy as file** if a destination re-encodes pasted data.
- Direct file drags and file-URL copies use separate read-only handoff copies. These outlive Clear and Quit. Expired copies are cleaned up on startup and periodically while running. The default retention is 24 hours, adjustable from 1 to 168. Keep a permanent copy for later use.
- Settings live in `~/Library/Application Support/RustyClipper/settings`. Optional recovery stores pending local file references and settings, never a clipboard history. You choose whether to restore the work. Files that changed are skipped. A folder watcher waits for stable new files and skips existing files, hidden files and RustyClipper outputs.
- The tray holds 64 items. Large files use disk staging. Direct clipboard bytes are limited to 64 MiB per item and 128 MiB per batch. The lossless PNG worker accepts up to 16,777,216 pixels.

## Browser edition

Open [web/index.html](web/index.html) locally or serve the [web folder](web) from a static HTTPS host. Choose still PNG, JPEG or WebP files and compatible videos. Select up to 32 files and 256 MB total, with a 48 MB ceiling per image.

1. Enter **Per file, MB**, **Batch total, MB** or both. Enable resizing if reducing quality alone cannot reach the target.
2. Compress and compare the results. Video uses real-time WebM recording. Keep the tab visible and check the audio before sharing. PDF, audio-only files, animated GIF and clipboard monitoring require the Mac app.
3. Download individual files or a ZIP. A ZIP has its own overhead and can exceed the cap even when the files fit. After an error, finished files remain downloadable. **Share** appears only for a complete selection on devices that accept those file types.

For mobile installation, serve the five web files together over HTTPS. Use the browser’s install or Add to Home Screen command where available. The offline worker caches the page, manifest and icons only. Reloading clears the tray. There is no public hosted instance in this repository. [Web deployment and tests](web/README.md)

## Command line and MCP

After building, run these commands from the checkout. Replace the example file paths with your own.

```sh
app="$PWD/target/RustyClipper.app/Contents/MacOS/rustyclipper"
"$app" compress --help
"$app" compress --total 2MB --max-size 1MB --out ./small --json Book.pdf Recording.mov Photo.jpg
```

The CLI starts in Smart mode without a cap. A combined cap stages the whole batch before publishing. Without a combined cap, files publish individually. Exit code 0 means success, 1 means a file failed or missed a cap, and 2 means invalid arguments. Use `--no-resize` to keep dimensions, `--strip` to request metadata removal and `--quality smart`, `--quality lossless` or `--quality aggressive` to choose a mode. CLI callers can still explicitly request `high`, `balanced` and `small` for older workflows.

For a trusted MCP client, set the command to the absolute executable path above and its arguments to `["mcp"]`. The stdio server exposes one [compress tool](src/mcp.rs). It reads local paths and writes files. An example tool input is

```json
{"files":["/path/to/Photo.jpg"],"maxSize":"500KB","total":"2MB","out":"/path/to/small"}
```

## Build, test and distribute

Use Rust 1.99+ and macOS with the Swift toolchain and SDK. The first build fetches locked dependencies. Set `WEBP_PREFIX` to the prefix of a compatible static libwebp installation for WebP encoding. The default is `/opt/homebrew/opt/webp`. The build uses the existing library when available. It does not install software.

```sh
sh macos/package.sh
open target/RustyClipper.app
cargo test --locked --features tooling
cargo clippy --locked --features tooling --all-targets -- -D warnings
xcrun swiftc -parse-as-library macos/Controls.swift tests/WindowChecks.swift -o target/window-checks
target/window-checks
swift tests/PNGCorpus.swift target/RustyClipper.app/Contents/MacOS/rustyclipper
swift tests/MediaChecks.swift target/RustyClipper.app/Contents/Helpers/MediaWorker
```

The tests use private pasteboards and synthetic data. A logged-in Mac session is needed for AppKit, hardware codecs and the optional four-second Metal test, `target/release/rustyclipper --measure-motion`. Generate sample inputs with `swift tests/MediaFixtures.swift target/fixtures-new` using a fresh output directory. Run `sh tests/check-batch.sh` to generate a PDF, movie and photo and exercise a 2 MB combined limit through the actual tray. It prints the location of the temporary test directory.

The build outputs a locally signed app and an optional Finder Quick Action at `target/Compress with RustyClipper.workflow`. Opening the workflow offers installation in Services. Finder **Open With** is also supported. Neither is installed by the build.

Distribution is separate. [release.sh](macos/release.sh) requires a Developer ID certificate, team ID and notary keychain profile, and only submits a copy to Apple with explicit `--notarize`. [update.sh](macos/update.sh) verifies a supplied local bundle, requires notarized builds of the same team, and supports an atomic update and rollback. Run either with `--help` first. Ad hoc builds are ineligible for that update path.

## Artwork and engineering notes

Edit [the folded page](assets/icon.svg), then run `swift macos/refresh-art.swift` from the repository root. This regenerates the launcher, native texture, web icons and inline SVG. Rebuild the app and update the web cache version when publishing changed assets.

[Workflow comparison](docs/comparison.md) · [Interactive benchmark](docs/comparison.html) · [Test notebook](docs/capability-comparison.md) · [Platform plan](docs/platforms.md) · [Original design](docs/design.md)
