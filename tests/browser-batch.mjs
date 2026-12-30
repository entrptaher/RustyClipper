// Run offline against the production page. Pass the previous index.html as
// an optional argument to compare identical generated batches and ZIP bytes.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const { chromium } = await import(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const app = new URL('../web/index.html', import.meta.url).href;
const browser = await chromium.launch({
  headless: true,
  executablePath: process.env.CHROME_BIN,
  args: ['--disable-background-networking', '--disable-sync'],
});

async function setup(url, n, w, h, cores = 8) {
  const page = await browser.newPage({ offline: true });
  page.setDefaultTimeout(5000);
  await page.addInitScript((cores) => {
    Object.defineProperty(navigator, 'hardwareConcurrency', { value: cores });
    Object.defineProperty(navigator, 'deviceMemory', { value: 8 });
  }, cores);
  await page.goto(url);
  await page.evaluate(
    async ({ n, w, h }) => {
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      const gradient = ctx.createLinearGradient(0, 0, w, h);
      gradient.addColorStop(0, '#ca3f4f');
      gradient.addColorStop(0.5, '#b927cc');
      gradient.addColorStop(1, '#ebbc08');
      ctx.fillStyle = gradient;
      ctx.fillRect(0, 0, w, h);
      const dt = new DataTransfer();
      for (let i = 0; i < n; i++) {
        ctx.fillStyle = '#ebefea';
        ctx.fillRect(4 * i, 10, 4 + i, 60);
        const blob = await new Promise((ok) => canvas.toBlob(ok, 'image/png'));
        dt.items.add(new File([blob], 'test' + i + '.png', { type: blob.type }));
      }
      $('format').value = 'webp';
      $('quality').value = '85';
      $('total').value = '';
      $('each').value = '';
      $('picker').files = dt.files;
      $('picker').dispatchEvent(new Event('change'));
      await Promise.all(Array.from(document.images, (image) => image.decode()));
    },
    { n, w, h },
  );
  return page;
}

async function run(page) {
  return page.evaluate(async () => {
    const start = performance.now();
    await $('start').onclick();
    const ms = performance.now() - start;
    if ($('download').hidden) throw Error($('feedback').textContent);
    const buf = await bundle.file.arrayBuffer();
    const digest = await crypto.subtle.digest('SHA-256', buf);
    return { ms, bytes: buf.byteLength, hash: Array.from(new Uint8Array(digest)).join('.') };
  });
}

async function cancelTest(cores, all) {
  const page = await setup(app, 4, 240, 180, cores);
  try {
    // Hold the first callbacks while exercising the actual buttons. The
    // browser still performs all encoding, including after cancellation.
    await page.evaluate(() => {
      window.waiting = [];
      const original = HTMLCanvasElement.prototype.toBlob;
      HTMLCanvasElement.prototype.toBlob = function (...args) {
        window.waiting.push(() => original.apply(this, args));
      };
      window.resume = () => {
        HTMLCanvasElement.prototype.toBlob = original;
        for (const encode of window.waiting) encode();
      };
    });
    await page.click('#start');
    await page.waitForFunction((n) => window.waiting.length === n, cores < 4 ? 1 : 2);
    if (all) await page.click('#stop');
    else {
      await page.getByRole('button', { name: 'Cancel test0.png' }).click();
      await page.getByRole('button', { name: 'Cancel test3.png' }).click();
    }
    await page.evaluate(() => window.resume());
    await page.waitForSelector('#start:visible');
    const outputs = await page
      .locator('#list a[download]')
      .evaluateAll((links) => links.map((a) => a.download));
    assert.deepEqual(outputs, all ? [] : ['test1.small.webp', 'test2.small.webp']);
    assert.equal(await page.isVisible('#download'), !all);
  } finally {
    await page.close();
  }
}

try {
  console.log('Chromium ' + browser.version());
  await cancelTest(8, false);
  await cancelTest(8, true);
  await cancelTest(2, false);
  console.log('Pair, serial fallback, queued and active cancellation passed');
  const urls = process.argv[2] ? [pathToFileURL(resolve(process.argv[2])).href, app] : [app];
  for (const [n, w, h] of [
    [12, 384, 288],
    [4, 1280, 800],
  ]) {
    const results = urls.map(() => []);
    // One serial correctness check, then alternate order on fresh pages.
    const serial = await setup(app, n, w, h, 2);
    const first = await run(serial);
    await serial.close();
    for (let k = 0; k < (urls.length === 1 ? 1 : 6); k++)
      for (let it = 0; it < urls.length; it++) {
        const idx = (it + k) % urls.length;
        const page = await setup(urls[idx], n, w, h);
        const result = await run(page);
        assert.equal(result.hash, first.hash, 'ZIP changed');
        if (k > 0) results[idx].push(result.ms);
        await page.close();
      }
    console.log(n + ' × ' + w + '×' + h + ' WebP 85, identical ZIP ' + first.bytes + ' bytes');
    if (urls.length > 1)
      console.log(
        'Median ms, previous / current',
        results.map((r) => r.sort((a, b) => a - b)[2].toFixed(1)),
      );
  }
} finally {
  await browser.close();
}
