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
const longImage = `long-${'w'.repeat(70)}.png`;

test.beforeAll(async () => {
  root = await mkdtemp(join(tmpdir(), 'sazanka-preview-ui-'));
  for (const name of ['00-top.png', 'zz-bottom.png', '日本語 + #.png', longImage]) await copyFile('tests/fixtures/preview.png', join(root, name));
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
const action = (page, name) => page.locator(`tr[data-action-for="${name}"]`);
const ready = async page => {
  await expect(page.locator('#preview')).toBeVisible();
  await expect(page.locator('#preview')).toHaveAttribute('data-state', 'ready');
};

test('only eligible action cells show magnifiers and metadata hover makes no request', async ({ page }) => {
  const requests = [];
  page.on('request', request => { if (preview(request.url())) requests.push(request.url()); });
  await page.goto(base);
  await expect(action(page, '00-top.png').getByRole('button', { name: 'Preview 00-top.png', exact: true }).locator('svg.lucide-search')).toBeVisible();
  await expect(action(page, 'document.pdf').locator('svg.lucide-search')).toBeVisible();
  await expect(action(page, 'file-00.txt').locator('svg.lucide-search')).toHaveCount(0);
  await expect(row(page, '00-top.png').locator('svg.lucide-search')).toHaveCount(0);
  await row(page, '00-top.png').getByRole('link').hover();
  await page.waitForTimeout(450);
  expect(requests).toHaveLength(0);
  await action(page, '00-top.png').hover();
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
      const target = action(page, name);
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
  await action(page, '00-top.png').hover();
  await ready(page);
  const blob = await page.locator('.preview-image').getAttribute('src');
  await page.mouse.move(0, 0);
  await expect(page.locator('.preview-image')).not.toHaveAttribute('src');
  expect(await page.evaluate(url => window.revokedPreviews.includes(url), blob)).toBe(true);
  await action(page, '00-top.png').hover();
  await ready(page);
  expect(requests).toBe(2);
  await row(page, '00-top.png').locator('td').nth(1).scrollIntoViewIfNeeded();
  const cell = await row(page, '00-top.png').locator('td').nth(1).boundingBox();
  await page.mouse.click(cell.x + cell.width / 2, cell.y + cell.height / 2);
  await expect(page).toHaveURL(`${base}/00-top.png`);
});

test('keyboard focus previews PDF page one and Escape/sort/resize dismiss', async ({ page }) => {
  await page.goto(base);
  const link = action(page, 'document.pdf').getByRole('button');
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
  await action(page, 'broken.png').hover();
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
    await action(page, '00-top.png').hover();
    await started;
    await page.screenshot({ path: test.info().outputPath('preview-loading.png') });
    await action(page, 'zz-bottom.png').scrollIntoViewIfNeeded();
    await page.mouse.move(0, 0);
    await action(page, 'zz-bottom.png').hover();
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
    await expect(action(page, '00-top.png').locator('svg.lucide-search')).toBeVisible();
    await row(page, '00-top.png').locator('td').nth(1).scrollIntoViewIfNeeded();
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
  await action(page, '日本語 + #.png').scrollIntoViewIfNeeded();
  await page.mouse.move(0, 0);
  await action(page, '日本語 + #.png').hover();
  await ready(page);
  const box = await page.locator('#preview').boundingBox();
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await page.screenshot({ path: test.info().outputPath('preview-narrow-size.png') });
});

test('scroll dismisses and pointer motion inside the same row can start a new preview', async ({ page }) => {
  await page.goto(base);
  const target = action(page, '00-top.png');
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
    document.querySelector('tr[data-action-for="document.pdf"] button').focus();
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  await page.waitForTimeout(450);
  expect(requests).toEqual([]);
  await expect(page.locator('#preview')).toBeHidden();
});

for (const device of [
  { name: 'phone', width: 390, height: 700, colorScheme: 'light', file: '00-top.png' },
  { name: 'tablet', width: 820, height: 1180, colorScheme: 'dark', file: '日本語 + #.png' },
]) {
  test(`${device.name} magnifier opens a bottom sheet and releases previews on close`, async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: device.width, height: device.height }, colorScheme: device.colorScheme, isMobile: true, hasTouch: true });
    const page = await context.newPage();
    await page.addInitScript(() => {
      window.revokedPreviews = [];
      const revoke = URL.revokeObjectURL.bind(URL);
      URL.revokeObjectURL = url => { window.revokedPreviews.push(url); revoke(url); };
    });
    let requests = 0;
    page.on('request', request => { if (preview(request.url())) requests++; });
    try {
      await page.goto(base);
      const button = action(page, device.file).getByRole('button', { name: `Preview ${device.file}`, exact: true });
      const target = await button.boundingBox();
      expect(target.width).toBeGreaterThanOrEqual(44);
      expect(target.height).toBeGreaterThanOrEqual(44);
      expect(requests).toBe(0);
      await button.tap();
      const sheet = page.getByRole('dialog', { name: device.file, exact: true });
      await expect(sheet).toBeVisible();
      await ready(page);
      await expect(page).toHaveURL(`${base}/`);
      await expect.poll(async () => {
        const box = await sheet.boundingBox();
        return Math.round(box.y + box.height);
      }).toBe(device.height);
      const box = await sheet.boundingBox();
      expect(box.x).toBeGreaterThanOrEqual(12);
      expect(box.x + box.width).toBeLessThanOrEqual(device.width - 12);
      expect((await sheet.locator('header').boundingBox()).height).toBe(44);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(device.width);
      const scrollBefore = await page.evaluate(() => window.scrollY);
      const scrollDelta = scrollBefore > 0 ? -300 : 300;
      await page.mouse.move(5, 5);
      await page.mouse.wheel(0, scrollDelta);
      await page.waitForTimeout(100);
      expect(await page.evaluate(() => window.scrollY)).toBe(scrollBefore);
      await page.screenshot({ path: test.info().outputPath(`preview-sheet-${device.name}.png`) });
      const blob = await page.locator('.preview-image').getAttribute('src');
      await page.getByRole('button', { name: 'Close preview', exact: true }).tap();
      await expect(sheet).toBeHidden();
      await expect(button).toBeFocused();
      await expect(button).toHaveAttribute('aria-expanded', 'false');
      expect(await page.evaluate(url => window.revokedPreviews.includes(url), blob)).toBe(true);
      await page.mouse.wheel(0, scrollDelta);
      await expect.poll(() => page.evaluate(() => window.scrollY)).not.toBe(scrollBefore);
      await button.tap();
      await ready(page);
      expect(requests).toBe(2);
      await page.setViewportSize({ width: device.height, height: device.width });
      await expect(sheet).toBeVisible();
      await expect.poll(async () => {
        const rotated = await sheet.boundingBox();
        return Math.round(rotated.y + rotated.height);
      }).toBe(device.width);
      const rotated = await sheet.boundingBox();
      expect(rotated.x).toBeGreaterThanOrEqual(12);
      expect(rotated.x + rotated.width).toBeLessThanOrEqual(device.height - 12);
      await page.touchscreen.tap(5, 5);
      await expect(sheet).toBeHidden();
      await expect(page.locator('html')).not.toHaveClass(/preview-sheet-open/);
    } finally { await context.close(); }
  });
}

test('keyboard magnifier keeps background controls inert and Escape restores its opener', async ({ page }) => {
  await page.goto(base);
  const button = action(page, 'document.pdf').getByRole('button', { name: 'Preview document.pdf', exact: true });
  await button.focus();
  await button.press('Enter');
  await expect(page.getByRole('dialog', { name: 'document.pdf', exact: true })).toBeVisible();
  await ready(page);
  const close = page.getByRole('button', { name: 'Close preview', exact: true });
  await expect(close).toBeFocused();
  await page.keyboard.press('Tab');
  const outside = row(page, '00-top.png').getByRole('link');
  await outside.focus();
  await expect(outside).not.toBeFocused();
  await close.focus();
  await page.keyboard.press('Escape');
  await expect(page.locator('#preview-sheet')).toBeHidden();
  await expect(button).toBeFocused();
  await page.waitForTimeout(450);
  await expect(page.locator('#preview')).toBeHidden();
});

test('closing a pending sheet aborts it and ignores its late response', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 700 }, isMobile: true, hasTouch: true });
  const page = await context.newPage();
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  let intercepted;
  const started = new Promise(resolve => { intercepted = resolve; });
  await page.route('**/00-top.png?sazanka-preview=1', async route => {
    intercepted();
    await gate;
    await route.fulfill({ contentType: 'image/png', path: 'tests/fixtures/preview.png' });
  });
  try {
    await page.goto(base);
    await action(page, '00-top.png').getByRole('button').tap();
    await started;
    await expect(page.locator('#preview')).toHaveAttribute('data-state', 'loading');
    await expect(page.locator('#preview-sheet')).toHaveCSS('transform', 'none');
    await page.screenshot({ path: test.info().outputPath('preview-sheet-loading.png') });
    await page.getByRole('button', { name: 'Close preview', exact: true }).tap();
    await action(page, 'document.pdf').getByRole('button').tap();
    await ready(page);
    release();
    await expect(page.locator('.preview-image')).toHaveAttribute('alt', 'Preview of document.pdf');
    await expect(page.getByRole('dialog', { name: 'document.pdf', exact: true })).toBeVisible();
  } finally { release(); await context.close(); }
});

test('an unavailable sheet can close and touch navigation still opens the original file', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 820, height: 1180 }, isMobile: true, hasTouch: true });
  const page = await context.newPage();
  try {
    await page.goto(base);
    await action(page, 'broken.png').getByRole('button').tap();
    await expect(page.getByRole('dialog', { name: 'broken.png', exact: true })).toBeVisible();
    await expect(page.locator('#preview')).toHaveAttribute('data-state', 'unavailable');
    await expect(page.locator('.preview-status')).toHaveText('Preview unavailable');
    await page.getByRole('button', { name: 'Close preview', exact: true }).tap();
    await row(page, 'broken.png').getByRole('link').tap();
    await expect(page).toHaveURL(`${base}/broken.png`);
  } finally { await context.close(); }
});

test('without JavaScript preview controls are hidden and metadata retains native navigation', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 700 }, isMobile: true, hasTouch: true, javaScriptEnabled: false });
  const page = await context.newPage();
  try {
    await page.goto(base);
    await expect(page.locator('#preview-actions')).toBeHidden();
    await row(page, '00-top.png').locator('td').nth(1).scrollIntoViewIfNeeded();
    const target = await row(page, '00-top.png').locator('td').nth(1).boundingBox();
    await page.touchscreen.tap(target.x + target.width / 2, target.y + target.height / 2);
    await expect(page).toHaveURL(`${base}/00-top.png`);
  } finally { await context.close(); }
});

for (const width of [390, 820]) {
  test(`fixed action table stays aligned with single-line names, scrolling and sorting at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(base);
    await page.evaluate(() => document.fonts.ready);
    const aligned = () => page.evaluate(() => {
      const left = [...document.querySelectorAll('#entries > tr')];
      const right = [...document.querySelectorAll('#actions > tr')];
      return left.length === right.length && left.every((entry, i) => {
        const target = right[i];
        if (entry.dataset.name !== target.dataset.actionFor) return false;
        const a = entry.getBoundingClientRect();
        const b = target.getBoundingClientRect();
        return Math.abs(a.top - b.top) <= 1 && Math.abs(a.height - b.height) <= 1;
      });
    });
    await expect.poll(aligned).toBe(true);
    const label = row(page, longImage).getByRole('link').locator('span').last();
    await expect(label).toHaveText(longImage);
    await expect(label).toHaveAttribute('title', longImage);
    expect((await label.boundingBox()).height).toBeLessThanOrEqual(21);
    expect(await label.evaluate(el => el.scrollWidth > el.clientWidth)).toBe(true);
    const time = row(page, '00-top.png').locator('time');
    expect((await time.boundingBox()).height).toBeLessThanOrEqual(21);
    expect(await time.evaluate(el => {
      const text = el.getBoundingClientRect();
      const cell = el.closest('td').getBoundingClientRect();
      return text.left >= cell.left && text.right <= cell.right;
    })).toBe(true);
    const button = action(page, '00-top.png').getByRole('button');
    const before = await button.boundingBox();
    const scroller = page.locator('#file-list-scroll');
    await scroller.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    if (width === 390) expect(await scroller.evaluate(el => el.scrollLeft)).toBeGreaterThan(0);
    const after = await button.boundingBox();
    expect(after.x).toBeCloseTo(before.x, 1);
    expect(after.x + after.width).toBeLessThanOrEqual(width);
    await expect(button).toBeInViewport({ ratio: 1 });
    await expect(page.locator('#preview-actions th')).toHaveText('');
    await page.screenshot({ path: test.info().outputPath(`preview-actions-scrolled-${width}.png`) });
    for (const name of ['Size', 'Name']) {
      await page.getByRole('button', { name, exact: true }).click();
      await expect.poll(aligned).toBe(true);
    }
    await scroller.evaluate(el => { el.scrollLeft = 0; });
    await page.mouse.move(0, 0);
    await page.screenshot({ path: test.info().outputPath(`preview-actions-${width}.png`) });
    await page.setViewportSize({ width: width === 390 ? 820 : 390, height: 900 });
    await expect.poll(aligned).toBe(true);
  });
}
