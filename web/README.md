# RustyClipper in the browser

Open `index.html` directly for local use. Pick files, enter a limit in decimal MB and compress. The page keeps working without internet. Save results before closing the tab.

## Installable edition

Serve `index.html`, `app.webmanifest`, `worker.js`, `icon-192.png` and `icon-512.png` together in a dedicated HTTPS directory. Serve the worker as JavaScript and the manifest as `application/manifest+json`. No backend or upload endpoint is needed. The offline cache stores just the two icons, page and manifest. Bump the version in [worker.js](worker.js) on each release, then close open tabs and reopen to test the new version.

Installation depends on [browser support and the secure origin](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_installable). File sharing requires [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/share), supported types and a tap or click. Choose the destination in the system dialog. Download remains available if the dialog is dismissed or unavailable.

## Verify locally

From the repository root, with Node and Playwright Core already available, run `node tests/browser.mjs`. Set `PLAYWRIGHT_CORE` to the absolute module entry point and `CHROME_BIN` to the browser executable if they are outside the default locations.

The test opens a temporary loopback host for the worker and closes it on exit. It checks 320 and 390 pixel touch layouts with a simulated share sheet, offline reload, the cache allowlist, cancellation, size limits, and a 1280 pixel local-file download fallback. It uses generated screenshots. Test real sharing on a physical device before release.
