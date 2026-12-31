// Local fixtures only. Requires Node 22+, Playwright Core and FFmpeg with VP8.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { crc32, deflateSync, inflateSync } from 'node:zlib';

const { chromium } = await import(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const app = new URL('../web/index.html', import.meta.url);
const browser = await chromium.launch({
  headless: true, executablePath: process.env.CHROME_BIN,
  args: ['--disable-background-networking', '--disable-sync'],
});
const tmp = await mkdtemp(join(tmpdir(), 'rusty-modes-'));
const word = (value) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(value);
  return b;
};
const chunk = (name, data) => {
  const body = Buffer.concat([Buffer.from(name), data]);
  return Buffer.concat([word(data.length), body, word(crc32(body))]);
};
const scanlines = Buffer.alloc(128 * (1 + 4 * 128));
for (let y = 0; y < 128; y++) for (let x = 0; x < 128; x++) {
  const offset = y * 513 + 1 + x * 4;
  scanlines.set([246, 93, 53, x * 2], offset);
}
const png = (packed) => Buffer.concat([
  Buffer.from('89504e470d0a1a0a', 'hex'),
  chunk('IHDR', Buffer.concat([word(128), word(128), Buffer.from([8, 6, 0, 0, 0])])),
  chunk('tEXt', Buffer.from('Comment\0metadata preserved')),
  chunk('IDAT', packed),
  chunk('IEND', Buffer.alloc(0)),
]);
const input = png(deflateSync(scanlines, { level: 0 }));
try {
  const page = await browser.newPage({ offline: true, viewport: { width: 320, height: 840 } });
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto(app.href);
  assert.equal(await page.inputValue('#mode'), 'smart');
  assert.equal(await page.inputValue('#preset'), '');
  assert.equal(await page.isVisible('#caps'), false);
  for (const n of ['10', '20', '100']) {
    await page.selectOption('#preset', n);
    assert.equal(await page.inputValue('#total'), n);
  }
  await page.selectOption('#scope', 'each');
  assert.equal(await page.inputValue('#each'), '100');
  assert.equal(await page.inputValue('#total'), '');
  await page.fill('#each','0.001');
  assert.equal(await page.inputValue('#preset'), 'custom');
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.selectOption('#scope','both');
  assert.equal(await page.inputValue('#total'), '0.001');
  await page.fill('#total','0.05');
  assert.equal(await page.inputValue('#each'), '0.001');
  await page.selectOption('#scope','each');
  assert.equal(await page.inputValue('#total'), '');
  assert.equal(await page.inputValue('#each'), '0.001');
  await page.selectOption('#mode', 'lossless');
  await page.setInputFiles('#picker', {name:'alpha.png', mimeType:'image/png', buffer:input});
  const compress = () => page.evaluate(() => $('start').onclick());
  const output = async () => Buffer.from(await page.evaluate(async () =>
    Array.from(new Uint8Array(await bundle.file.arrayBuffer()))));
  await compress();
  const result = await output();
  assert(result.length <= 1000 && result.length < input.length);
  const start = result.indexOf('IDAT'), payload = result.subarray(start + 4, start + 4 + result.readUInt32BE(start - 4));
  assert.deepEqual(inflateSync(payload), scanlines);
  assert.deepEqual(result, png(payload));
  console.log('Lossless PNG', input.length, '→', result.length, 'bytes. Scanlines, alpha and metadata preserved.');
  await page.selectOption('#preset', '');
  assert.equal(await page.inputValue('#each'), '');
  await page.selectOption('#mode','smart');
  assert.equal(await page.isVisible('#download'), false);
  await compress();
  const smart = (await output()).length;
  assert.match(await page.textContent('#feedback'), /25 image areas/);
  await page.selectOption('#mode','aggressive');
  assert.equal(await page.inputValue('#quality'), '58');
  await compress();
  const aggressive = (await output()).length;
  assert(smart <= input.length && aggressive <= input.length);
  console.log('Auto output bytes', {smart, aggressive});
  const video = join(tmp, 'sample.webm');
  execFileSync('ffmpeg', ['-v','error','-f','lavfi','-i','testsrc2=duration=2:size=480x270:rate=24',
    '-c:v','libvpx','-b:v','1500k',video]);
  await page.setInputFiles('#picker',video);
  await page.selectOption('#mode', 'smart');
  await page.selectOption('#preset','custom');
  assert(await page.isDisabled('#start'));
  await page.fill('#each','0.001');
  await page.waitForSelector('#advice:visible');
  assert.match(await page.textContent('#advice'), /Try about/);
  await page.selectOption('#mode','lossless');
  await compress();
  assert.equal(await page.isVisible('#download'), false);
  assert.match(await page.textContent('#advice'), /Lossless needs/);
  await page.selectOption('#preset','');
  await compress();
  assert.deepEqual(await output(), await readFile(video));
  await page.selectOption('#mode','smart');
  await compress();
  assert((await output()).length <= (await readFile(video)).length);
  assert.deepEqual(errors, []);
  console.log('Video warning, impossible cap, byte-exact original and Smart video checks passed.');
} finally {
  await browser.close();
  await rm(tmp, { recursive:true, force:true });
}
