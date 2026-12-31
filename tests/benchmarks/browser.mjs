// Usage: node browser.mjs path/to/web/index.html inputs new-output
import { mkdir, readdir } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const { chromium } = await import(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const [pagePath, inputs, out, format = 'webp'] = process.argv.slice(2);
await mkdir(out);
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/usr/bin/chromium', headless: true });
try {
  const page = await browser.newPage({ offline: true });
  await page.goto(pathToFileURL(resolve(pagePath)).href);
  const files = (await readdir(inputs)).filter(f => f.endsWith('.png')).sort();
  if (files.length !== 3) throw new Error('Expected three PNG fixtures');
  await page.setInputFiles('#picker', files.map(f => join(inputs, f)));
  // Build 13 folds manual format controls and hides unused limits.
  const current = await page.locator('#preset').count();
  if (current) {
    await page.selectOption('#preset', '');
    await page.click('#advanced > summary');
  }
  await page.selectOption('#format', format);
  await page.locator('#quality').evaluate(el => {
    el.value = '90';
    el.dispatchEvent(new Event('input', { bubbles: true }));
  });
  if (!current) {
    await page.uncheck('#resize');
    for (const id of ['#each','#total']) await page.fill(id, '');
  }
  await page.click('#start');
  await page.waitForSelector('#download:visible');
  const links = page.locator('#list a[download]');
  if (await links.count() !== files.length) throw new Error('Incomplete batch');
  for (let i=0; i<files.length; i++) {
    const link = links.nth(i);
    const name = await link.getAttribute('download');
    if (name !== files[i].replace(/\.png$/, '.small.' + format)) throw new Error('Unexpected output ' + name);
    const [download] = await Promise.all([page.waitForEvent('download'), link.click()]);
    await download.saveAs(join(out, files[i].replace(/\.png$/, '.' + format)));
  }
  console.log('Chromium ' + browser.version());
} finally {
  await browser.close();
}
