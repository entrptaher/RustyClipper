# RustyClipper in the browser

Open `index.html` directly for local use. Pick files, enter a limit in decimal MB and compress. The page keeps working without internet. Save results before closing the tab.

## Installable edition

Serve `index.html`, `app.webmanifest`, `worker.js`, `icon-192.png` and `icon-512.png` together in a dedicated HTTPS directory. Serve the worker as JavaScript and the manifest as `application/manifest+json`. No backend or upload endpoint is needed. The offline cache stores just the two icons, page and manifest. Bump the version in [worker.js](worker.js) on each release, then close open tabs and reopen to test the new version.

Installation depends on [browser support and the secure origin](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_installable). File sharing requires [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/share), supported types and a tap or click. Choose the destination in the system dialog. Download remains available if the dialog is dismissed or unavailable.

## Verify locally

From the repository root, with Node and Playwright Core already available, run `node tests/browser.mjs`. Set `PLAYWRIGHT_CORE` to the absolute module entry point and `CHROME_BIN` to the browser executable if they are outside the default locations.

The test opens a temporary loopback host for the worker and closes it on exit. It checks 320 and 390 pixel touch layouts with a simulated share sheet, offline reload, the cache allowlist, cancellation, size limits, and a 1280 pixel local-file download fallback. It uses generated screenshots. Test real sharing on a physical device before release.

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
