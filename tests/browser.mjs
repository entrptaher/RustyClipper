// Run with Node and playwright-core. No downloads, external hosts or real share targets.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';

const { chromium } = await import(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const app = new URL('../web/', import.meta.url);
const types = {
  'index.html': 'text/html',
  'app.webmanifest': 'application/manifest+json',
  'worker.js': 'text/javascript',
  'icon-192.png': 'image/png',
  'icon-512.png': 'image/png',
};
const server = createServer(async (req, res) => {
  const path = req.url.slice(1);
  if (req.method !== 'GET' || !Object.hasOwn(types, path)) return res.writeHead(404).end();
  res.writeHead(200, { 'Content-Type': types[path] });
  res.end(await readFile(new URL(path, app)));
});
const browser = await chromium.launch({
  headless: true, executablePath: process.env.CHROME_BIN,
  args: ['--disable-background-networking', '--disable-sync'],
});
try {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const url = 'http://127.0.0.1:' + server.address().port + '/index.html';
  const errors = [];
  for (const width of [320, 390, 1280]) {
    const touch = width < 500;
    const page = await browser.newPage({
      viewport: { width, height: 844 }, isMobile: touch, hasTouch: touch,
      colorScheme: width === 390 ? 'light' : 'dark',
      reducedMotion: width === 320 ? 'reduce' : 'no-preference',
    });
    page.setDefaultTimeout(5500);
    page.on('pageerror', (e) => errors.push(e.message));
    if (touch) await page.addInitScript(() => {
      Object.defineProperties(navigator, {
        canShare: { value: ({ files }) => files.every((f) => f instanceof File) },
        share: { value: async ({ files }) => {
          window.shared = files.map((f) => f.size);
          if (innerWidth === 320) throw new DOMException('Cancelled', 'AbortError');
        } },
      });
    });
    await page.goto(touch ? url : new URL('index.html', app).href);
    if (touch) {
      await page.waitForFunction(async () => (await navigator.serviceWorker.getRegistration())?.active);
      await page.context().setOffline(true);
      await page.reload();
      assert.equal(await page.evaluate(() => !!navigator.serviceWorker.controller), true);
    }
    const fits = async () => assert.equal(await page.evaluate(() =>
      document.documentElement.scrollWidth <= innerWidth), true, 'overflow at ' + width);
    await fits();
    if (process.env.SNAP_DIR) await page.screenshot({ path: process.env.SNAP_DIR + '/' + width + '.png', fullPage: true });
    await page.setInputFiles('#picker', ['ready.png', 'drop-zone.png'].map((f) =>
      fileURLToPath(new URL('../assets/media/' + f, import.meta.url))));
    await page.selectOption('#preset', 'custom');
    await page.fill('#total', '0.15');
    await page.click('#start');
    await page.waitForSelector('#download:visible');
    await fits();
    assert.match(await page.textContent('#download'), /ZIP/);
    if (touch) {
      await page.click('#share');
      const bytes = await page.evaluate(() => window.shared);
      assert.equal(bytes.length, 2);
      assert(bytes.reduce((a,b) => a+b) <= 150000);
      assert.equal(await page.isVisible('#notice'), false);
      await page.fill('#total', '0.001');
      assert.equal(await page.isVisible('#share'), false);
      const cached = await page.evaluate(async () => (await caches.keys()).length === 1 &&
        (await (await caches.open((await caches.keys())[0])).keys()).map((r) => new URL(r.url).pathname));
      assert.deepEqual(cached.sort(), Object.keys(types).filter((k) => k !== 'worker.js').map((k) => '/' + k).sort());
    } else {
      assert.equal(await page.isVisible('#share'), false);
    }
    console.log(width + 'px', await page.textContent('#download'));
    await page.context().close();
  }
  assert.deepEqual(errors, []);
} finally {
  server.close();
  await browser.close();
}
