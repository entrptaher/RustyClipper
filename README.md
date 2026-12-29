<img src="assets/bloodyclipper.svg" width="64" height="64" alt="">

# BloodyClipper

Compress images, videos, audio and PDFs locally on your Mac. Drop files onto the floating red drop, set a size limit, then drag the results into a message or paste them from the clipboard.

<p align="center">
  <a href="assets/media/bloodyclipper.mp4">
    <img src="assets/media/demo.gif" width="520" alt="BloodyClipper compresses a PDF, a movie and a photo to 1.66 MB under a combined 2 MB limit.">
  </a>
</p>

<p align="center">
  <a href="assets/media/bloodyclipper.mp4">Watch the batch demo</a> ·
  <a href="assets/media/hover.mp4">Hover animation</a> ·
  <a href="assets/media/drop-zone.png">Light screenshot</a> ·
  <a href="assets/media/ready.png">Dark screenshot</a>
</p>

The demo uses generated files and an offscreen capture of build 10. The macOS window buttons appear in the live app.

## Try it

On macOS, [build the app](#build-test-and-distribute) and open `target/BloodyClipper.app`. Click the red drop to see the tray. Drop files or folders onto it, the panel or the menu bar icon. Use **+** or ⌘O to browse. Paste with ⌘V.

For a smaller set of formats without a build, open the [offline browser edition](web/index.html) directly from your local checkout.

On first launch, BloodyClipper copies your existing preferences and presets from the previous app. If recovery was enabled, it also imports the saved list of pending files. The original data stays in place. Because the macOS app identifier changed, check **Open at login** in **Settings → General** if you used it before.

1. **Choose what leaves the tray.** A new explicit batch becomes the selection. Earlier results remain available. Background clipboard and watched-folder arrivals start unchecked. Click a checkbox or filename to include or exclude it. ⌘A toggles the selection.
2. **Set a destination.** Click **Set limit** or ⌘F. Use a per-file cap, a combined cap or both. You can restrict count and extensions, reserve headroom, protect the original resolution or allow resizing. The panel supports decimal MB and binary MiB. To apply changes to the selection, use **…** beside **Save** in Limits or Export.
3. **Compress.** Auto-compress starts on. Turn it off to stage files. Click **Balanced** to choose a quality level for new files and checked, unlocked waiting items. **Compress** or Return starts only the checked waiting items. Copies added during that run stay queued.
4. **Check the result.** Click a thumbnail or press Space to compare. Each row has a **…** menu for edits, retry from the original, undo, priority, reordering, pinning, size locking, copying as a file and Save As. ⌘S saves a new copy without replacing an existing file.
5. **Drag to chat.** A check means the selection passed the current size, count and format checks. Drag the drop or use the tray’s **Drag to chat** control. The set freezes on mouse-down. A partial batch shows how many are ready and offers a separate **Drag N now** action. Drag a single result to use just that file. A successful drop deselects unpinned items. Cancellation keeps the selection. Always check the receiving draft. An accepted file drag cannot prove an upload completed.

Drag the floating drop to move it when nothing is selected. With files selected, hold ⌥ while dragging to move the drop without attaching them. Drag the title in the tray or settings to move the open window.

The yellow button or ⌘M shrinks BloodyClipper to the floating drop. Click the drop to return, including to unfinished settings. From the tray, Esc or a click on the small drop beside the title also works. The red button or ⌘W hides the window and keeps jobs running. Hover over the floating drop to reveal its **×**. Click the menu bar drop to hide or restore the same view. Right-click it for more options. ⌘⇧U opens the full tray when the global shortcut is enabled. ⌘Q quits BloodyClipper.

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

- Use the sliders or ⌘, for Settings. All four sections share one draft. **Save** commits changes and **Cancel** discards them. **General** includes notifications, motion, the keyboard shortcut, screen position and **Open at login**. Starting BloodyClipper when you sign in is opt-in and may require approval in System Settings.
- Manage named presets under **Limits**, configure formats and output under **Export**, and set up the watched folder, recovery, clipboard rules and share retention under **Automation**.
- **Collect clipboard** starts off. It gathers supported new images, PDFs and file references. It skips text and private pasteboard markers. Exclusions use the frontmost app's name or bundle ID, which may differ from the clipboard owner. Closely spaced copies can be missed. Pause for 15 minutes from the menu.
- Background collection leaves the board unchanged unless you explicitly allow replacement for extensions. Manual paste can copy back a completed smaller batch. A changed clipboard or partial batch prevents automatic replacement. ⌘C copies the selection. Use **Copy as file** if a destination re-encodes pasted data.
- Direct file drags and file-URL copies use separate read-only handoff copies. These outlive Clear and Quit. Expired copies are cleaned up on startup and periodically while running. The default retention is 24 hours, adjustable from 1 to 168. Keep a permanent copy for later use.
- Settings live in `~/Library/Application Support/BloodyClipper/settings`. Optional recovery stores pending local file references and settings, never a clipboard history. You choose whether to restore the work. Files that changed are skipped. A folder watcher waits for stable new files and skips existing files, hidden files and BloodyClipper outputs.
- The tray holds 64 items. Large files use disk staging. Direct clipboard bytes are limited to 64 MiB per item and 128 MiB per batch. The lossless PNG worker accepts up to 16,777,216 pixels.

## Browser edition

Open [web/index.html](web/index.html) locally. No server or installation is needed. It handles PNG, JPEG, WebP and browser-playable videos, with manual selection, comparison, target sizes and ZIP export. Video encoding needs captureStream and MediaRecorder, runs in real time and requires a visible tab. Browser compatibility varies. PDFs, native monitoring and Finder integration belong to the Mac build.

## Build, test and distribute

Use Rust 1.99+ and macOS with the Swift toolchain and SDK. The first build fetches locked dependencies. Set `WEBP_PREFIX` to the prefix of a compatible static libwebp installation for WebP encoding. The default is `/opt/homebrew/opt/webp`. The build uses the existing library when available. It does not install software.

```sh
sh macos/package.sh
open target/BloodyClipper.app
cargo test --locked --features tooling
cargo clippy --locked --features tooling --all-targets -- -D warnings
xcrun swiftc -parse-as-library macos/Controls.swift tests/WindowChecks.swift -o target/window-checks
target/window-checks
swift tests/PNGCorpus.swift target/BloodyClipper.app/Contents/MacOS/bloodyclipper
swift tests/MediaChecks.swift target/BloodyClipper.app/Contents/Helpers/MediaWorker
```

The tests use private pasteboards and synthetic data. A logged-in Mac session is needed for AppKit, hardware codecs and the optional four-second Metal test, `target/release/bloodyclipper --measure-motion`. Generate sample inputs with `swift tests/MediaFixtures.swift target/fixtures-new` using a fresh output directory. Run `sh tests/check-batch.sh` to generate a PDF, movie and photo and exercise a 2 MB combined limit through the actual tray. It prints the location of the temporary test directory.

The build outputs a locally signed app and an optional Finder Quick Action at `target/Compress with BloodyClipper.workflow`. Opening the workflow offers installation in Services. Finder **Open With** is also supported. Neither is installed by the build.

Distribution is separate. [release.sh](macos/release.sh) requires a Developer ID certificate, team ID and notary keychain profile, and only submits a copy to Apple with explicit `--notarize`. [update.sh](macos/update.sh) verifies a supplied local bundle, requires notarized builds of the same team, and supports an atomic update and rollback. Run either with `--help` first. Ad hoc builds are ineligible for that update path.

See [the competitive review](docs/competitive-review.md) for the rationale and [the design draft](docs/design.md) for longer-term goals.
