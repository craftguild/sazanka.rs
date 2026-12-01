import { test, expect } from '@playwright/test';
import { mkdtemp, copyFile, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { once } from 'node:events';

let root;
let server;
let base;
const preview = url => url.includes('?sazanka-preview=1');

test.beforeAll(async () => {
  root = await mkdtemp(join(tmpdir(), 'sazanka-preview-ui-'));
  for (const name of ['00-top.png', 'zz-bottom.png', '日本語 + #.png']) await copyFile('tests/fixtures/preview.png', join(root, name));
  await copyFile('tests/fixtures/preview.pdf', join(root, 'document.pdf'));
  await writeFile(join(root, 'broken.png'), 'broken');
  for (let i = 0; i < 20; i++) await writeFile(join(root, `file-${String(i).padStart(2, '0')}.txt`), 'text');
  const target = process.platform === 'darwin' ? 'aarch64-apple-darwin' : 'x86_64-unknown-linux-gnu';
  const binary = process.env.SAZANKA_BIN || resolve(`target/${target}/release/sazanka`);
  server = spawn(binary, ['serve', '--document-root', root, '--enable-index', '--bind-host', '127.0.0.1', '--bind-port', '0', '--json'], { stdio: ['ignore', 'ignore', 'pipe'] });
  base = await new Promise((accept, reject) => {
    let pending = '';
    const watchdog = setTimeout(() => reject(new Error('preview server did not start')), 10_000);
    server.once('error', reject);
    server.stderr.on('data', bytes => {
      pending += bytes;
      const lines = pending.split('\n');
      pending = lines.pop();
      for (const line of lines) {
        const value = JSON.parse(line);
        if (value.event === 'serving') { clearTimeout(watchdog); accept(`http://${value.listen_addr}`); }
      }
    });
  });
});

test.afterAll(async () => {
  if (server && server.exitCode === null) {
    server.kill('SIGTERM');
    const watchdog = setTimeout(() => server.kill('SIGKILL'), 8_000);
    await once(server, 'exit');
    clearTimeout(watchdog);
  }
  if (root) await rm(root, { recursive: true, force: true });
});

const row = (page, name) => page.locator(`tr[data-name="${name}"]`);
const ready = async page => {
  await expect(page.locator('#preview')).toBeVisible();
  await expect(page.locator('#preview')).toHaveAttribute('data-state', 'ready');
};

test('Lucide magnifiers follow eligible filenames and quick hover makes no request', async ({ page }) => {
  const requests = [];
  page.on('request', request => { if (preview(request.url())) requests.push(request.url()); });
  await page.goto(base);
  await expect(row(page, '00-top.png').locator('a > .preview-indicator svg.lucide-search')).toBeVisible();
  await expect(row(page, 'document.pdf').locator('svg.lucide-search')).toBeVisible();
  await expect(row(page, 'file-00.txt').locator('svg.lucide-search')).toHaveCount(0);
  expect(await row(page, '00-top.png').locator('.preview-indicator').evaluate(el => el.previousElementSibling?.textContent)).toBe('00-top.png');
  await row(page, '00-top.png').hover();
  await page.mouse.move(0, 0);
  await page.waitForTimeout(450);
  expect(requests).toHaveLength(0);
  await expect(page.locator('#preview')).toBeHidden();
});

test('pointer-anchored bubble selects below/above and stays inside viewport in both themes', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 650 });
  const violations = [];
  page.on('console', message => { if (message.type() === 'error' && message.text().includes('Content Security Policy')) violations.push(message.text()); });
  for (const theme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme: theme });
    await page.goto(base);
    for (const [name, expectedSide] of [['00-top.png', 'below'], ['zz-bottom.png', 'above']]) {
      const target = row(page, name);
      await target.scrollIntoViewIfNeeded();
      const rect = await target.boundingBox();
      const point = { x: rect.x + rect.width - 10, y: rect.y + rect.height / 2 };
      await page.mouse.move(point.x, point.y);
      await ready(page);
      const bubble = page.locator('#preview');
      await expect(bubble).toHaveAttribute('data-side', expectedSide);
      const box = await bubble.boundingBox();
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(900);
      expect(box.y + box.height).toBeLessThanOrEqual(650);
      if (expectedSide === 'below') expect(box.y).toBeGreaterThan(point.y);
      else expect(box.y + box.height).toBeLessThan(point.y);
      const arrow = await bubble.evaluate(el => Number.parseFloat(el.style.getPropertyValue('--preview-arrow-x')));
      expect(Math.abs(box.x + arrow - point.x)).toBeLessThan(2);
      expect(await bubble.evaluate(el => getComputedStyle(el).pointerEvents)).toBe('none');
      await page.screenshot({ path: test.info().outputPath(`preview-${theme}-${expectedSide}.png`) });
      await page.mouse.move(0, 0);
      await expect(bubble).toBeHidden();
    }
  }
  expect(violations).toEqual([]);
});

test('repeated hover regenerates and revokes its previous object URL', async ({ page }) => {
  await page.addInitScript(() => {
    window.revokedPreviews = [];
    const revoke = URL.revokeObjectURL.bind(URL);
    URL.revokeObjectURL = url => { window.revokedPreviews.push(url); revoke(url); };
  });
  let requests = 0;
  page.on('request', request => { if (preview(request.url())) requests++; });
  await page.goto(base);
  await row(page, '00-top.png').hover();
  await ready(page);
  const blob = await page.locator('.preview-image').getAttribute('src');
  await page.mouse.move(0, 0);
  await expect(page.locator('.preview-image')).not.toHaveAttribute('src');
  expect(await page.evaluate(url => window.revokedPreviews.includes(url), blob)).toBe(true);
  await row(page, '00-top.png').hover();
  await ready(page);
  expect(requests).toBe(2);
  const cell = await row(page, '00-top.png').locator('td').nth(1).boundingBox();
  await page.mouse.click(cell.x + cell.width / 2, cell.y + cell.height / 2);
  await expect(page).toHaveURL(`${base}/00-top.png`);
});

test('keyboard focus previews PDF page one and Escape/sort/resize dismiss', async ({ page }) => {
  await page.goto(base);
  const link = row(page, 'document.pdf').getByRole('link');
  await link.focus();
  await ready(page);
  await expect(link).toHaveAttribute('aria-describedby', 'preview');
  expect(await page.locator('.preview-image').evaluate(img => [img.naturalWidth, img.naturalHeight])).toEqual([160, 100]);
  await page.keyboard.press('Escape');
  await expect(page.locator('#preview')).toBeHidden();
  await expect(link).not.toHaveAttribute('aria-describedby');
  await page.locator('nav a').focus();
  await link.focus();
  await ready(page);
  await page.getByRole('button', { name: 'Size', exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#preview')).toBeHidden();
  await link.focus();
  await ready(page);
  await page.setViewportSize({ width: 390, height: 700 });
  await expect(page.locator('#preview')).toBeHidden();
});

test('unsupported generation shows unavailable while ordinary navigation stays usable', async ({ page }) => {
  await page.goto(base);
  await row(page, 'broken.png').hover();
  await expect(page.locator('#preview')).toHaveAttribute('data-state', 'unavailable');
  await expect(page.locator('#preview')).toHaveText('Preview unavailable');
  await row(page, 'broken.png').getByRole('link').click();
  await expect(page).toHaveURL(`${base}/broken.png`);
});

test('a dismissed slow response cannot replace a newer preview', async ({ page }) => {
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  let intercepted;
  const started = new Promise(resolve => { intercepted = resolve; });
  await page.route('**/00-top.png?sazanka-preview=1', async route => {
    intercepted();
    await gate;
    await route.fulfill({ contentType: 'image/png', path: 'tests/fixtures/preview.png' });
  });
  await page.goto(base);
  try {
    await row(page, '00-top.png').hover();
    await started;
    await page.screenshot({ path: test.info().outputPath('preview-loading.png') });
    await row(page, 'zz-bottom.png').scrollIntoViewIfNeeded();
    await page.mouse.move(0, 0);
    await row(page, 'zz-bottom.png').hover();
    await ready(page);
    await expect(page.locator('.preview-image')).toHaveAttribute('alt', 'Preview of zz-bottom.png');
    release();
    await page.waitForTimeout(150);
    await expect(page.locator('.preview-image')).toHaveAttribute('alt', 'Preview of zz-bottom.png');
  } finally { release(); }
});

test('touch retains visible eligibility icons and native row navigation without preview requests', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 700 }, isMobile: true, hasTouch: true });
  const page = await context.newPage();
  const requests = [];
  page.on('request', request => { if (preview(request.url())) requests.push(request.url()); });
  try {
    await page.goto(base);
    await expect(row(page, '00-top.png').locator('svg.lucide-search')).toBeVisible();
    const cell = await row(page, '00-top.png').locator('td').nth(1).boundingBox();
    await page.touchscreen.tap(cell.x + cell.width / 2, cell.y + cell.height / 2);
    await expect(page).toHaveURL(`${base}/00-top.png`);
    expect(requests).toEqual([]);
  } finally { await context.close(); }
});

test('narrow desktop preview fits horizontally with encoded Unicode filenames', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 700 });
  await page.goto(base);
  const target = row(page, '日本語 + #.png');
  await target.locator('td').nth(1).evaluate(cell => { cell.textContent = '1023.9 MiB'; });
  await target.scrollIntoViewIfNeeded();
  await page.mouse.move(0, 0);
  await target.hover();
  await ready(page);
  const box = await page.locator('#preview').boundingBox();
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await page.screenshot({ path: test.info().outputPath('preview-narrow-size.png') });
});

test('scroll dismisses and pointer motion inside the same row can start a new preview', async ({ page }) => {
  await page.goto(base);
  const target = row(page, '00-top.png');
  await target.hover();
  await ready(page);
  const box = await target.boundingBox();
  await page.mouse.wheel(0, 2);
  await expect(page.locator('#preview')).toBeHidden();
  await page.mouse.move(box.x + box.width / 2 + 2, box.y + box.height / 2);
  await ready(page);
});

test('Escape immediately after keyboard focus cancels the deferred preview', async ({ page }) => {
  const requests = [];
  page.on('request', request => { if (preview(request.url())) requests.push(request.url()); });
  await page.goto(base);
  await page.evaluate(() => {
    document.querySelector('tr[data-name="document.pdf"] a').focus();
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  await page.waitForTimeout(450);
  expect(requests).toEqual([]);
  await expect(page.locator('#preview')).toBeHidden();
});
