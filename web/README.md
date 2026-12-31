# RustyClipper in the browser

Open `index.html` directly, choose your files and press **Compress**. Smart starts with no size limit. Processing works offline. Save results before closing the tab.

## Pick a mode

- **Smart** checks 25 patches of the original against each decoded WebP candidate. It tries quality 74, 85 and 94 in order until the mean absolute difference across sampled RGBA channels is at most 3 on a 0–255 scale. If the original fits and a candidate is larger or all fail this check, the app keeps the original. Sampling can miss fine detail. Use the comparison slider before sharing.
- **Lossless** tries to repack PNG scanlines with the browser’s built-in deflate support, preserving the original pixel data, palette, transparency and metadata. Other files stay byte-for-byte unchanged. A limit too small for that result fails without silently switching modes. Original metadata may include location data.
- **Aggressive** starts at WebP quality 58 and gives video and audio lower bitrate targets. Actual savings depend on the content.

**Image format and quality** lets you override Auto with WebP, JPEG or PNG. Choosing WebP or JPEG exposes the manual quality slider instead of Smart sampling. Changing modes resets the format to Auto. The browser uses real-time WebM recording for video. Check the audio and picture before sending.

## Optional size limits

Choose Chat (10 MB), Email (20 MB), Upload (100 MB) or enter a custom limit between 0.001 and 256 decimal MB. The presets are editable examples. Select **Entire batch**, **Each file** or **Both** for separate caps. A ZIP can add overhead to the combined total. Resizing requires opting in and is unavailable in Lossless mode.

A tight cap can force a lower image quality than Smart would choose. The app then shows an approximate alternative size based on the tested bytes. Video advice uses actual clip duration and dimensions to estimate a target with room for audio. It cannot predict visual quality or the receiving service’s rules. The tray still accepts at most 32 files or 256 MB of inputs, even with no output cap.

## Installable edition

Serve `index.html`, `app.webmanifest`, `worker.js`, `icon-192.png` and `icon-512.png` together in a dedicated HTTPS directory. Serve the worker as JavaScript and the manifest as `application/manifest+json`. No backend or upload endpoint is needed. The offline cache stores just the two icons, page and manifest. Bump the version in [worker.js](worker.js) on each release, then close open tabs and reopen to test the new version.

Installation depends on [browser support and the secure origin](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_installable). File sharing requires [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/share), supported types and a tap or click. Choose the destination in the system dialog. Download remains available if the dialog is dismissed or unavailable.

## Verify locally

From the repository root, with Node and Playwright Core already available, run `node tests/browser.mjs`. Set `PLAYWRIGHT_CORE` to the absolute module entry point and `CHROME_BIN` to the browser executable if they are outside the default locations.

The test opens a temporary loopback host for the worker and closes it on exit. It checks 320 and 390 pixel touch layouts with a simulated share sheet, offline reload, the cache allowlist, cancellation, size limits, and a 1280 pixel local-file download fallback. It uses generated screenshots. Test real sharing on a physical device before release.

Run `node tests/browser-modes.mjs` with Node 22+, Playwright Core and FFmpeg with VP8 support to check the presets, scope changes, sampled Smart output, PNG scanline and metadata preservation, video advice and Lossless fallback. Generated fixtures stay in a temporary directory.

## Batch performance

On devices reporting at least four logical processors, the app can encode two small stills at once. Both must be at most 4 MB and 4 megapixels each. Videos, larger images and devices reporting less than 4 GB memory use the serial path. Pairing can increase peak memory. It keeps the same browser codecs, quality search, file budgets and ZIP order, with no extra download.

Run `node tests/browser-batch.mjs` to check cancellation and compare ZIPs against the serial path. For an A/B timing run, supply a previous copy of the page.

```sh
previous=$(mktemp -d)
git show c2ab713:web/index.html > "$previous/index.html"
node tests/browser-batch.mjs "$previous/index.html"
```

One local run on Apple silicon with headless Chromium 145.0.7632.6 and generated PNG gradients gave these median times.

| Inputs | Previous | Paired | ZIP bytes in both |
|---|---:|---:|---:|
| 12 images at 384 × 288 | 67.8 ms | 41.7 ms | 28,000 |
| 4 images at 1280 × 800 | 165.4 ms | 90.1 ms | 34,290 |

Each page ran once to warm up and five more times in alternating order. The test fixes browser hints at eight logical processors and 8 GB memory, converts to WebP at quality 85 without size caps, and verifies matching SHA-256 digests. Timing covers the compression action through ZIP creation on a fresh page, excluding navigation, fixture setup, hashing and disk download. Other browsers, files and devices may behave differently.
