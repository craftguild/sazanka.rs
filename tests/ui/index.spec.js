import { test, expect } from '@playwright/test';
import { mkdtemp, mkdir, writeFile, utimes, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { once } from 'node:events';

let root;
let server;
let base;
const hostile = '<img src=x onerror=alert(1)>&".txt';
const longName = 'a'.repeat(200);
const longJapaneseName = '日本語'.repeat(25);

test.beforeAll(async () => {
  root = await mkdtemp(join(tmpdir(), 'sazanka-ui-'));
  await mkdir(join(root, 'downloads'));
  await mkdir(join(root, 'downloads', 'nested & 日本語'));
  await mkdir(join(root, 'downloads', longName, longJapaneseName), { recursive: true });
  await mkdir(join(root, 'downloads', 'precision'));
  for (const [name, modified] of [['z-old.txt', 1704067200.1], ['m-tie.txt', 1704067200.1], ['a-new.txt', 1704067200.9]]) {
    const path = join(root, 'downloads', 'precision', name);
    await writeFile(path, 'timestamp fixture');
    await utimes(path, modified, modified);
  }
  await mkdir(join(root, 'empty'));
  await writeFile(join(root, 'downloads', '日本語 + file.txt'), 'nested');
  await writeFile(join(root, 'Apple.txt'), 'abc');
  await writeFile(join(root, 'beta.bin'), Buffer.alloc(2048));
  await writeFile(join(root, 'mystery.zzznotknown'), Buffer.from([0, 255, 1, 2]));
  await writeFile(join(root, 'image.custom'), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));
  await writeFile(join(root, 'notes'), '日本語のテキスト\n');
  await writeFile(join(root, 'main.rs'), 'fn main() {}');
  await writeFile(join(root, 'bundle.zip'), 'archive');
  await writeFile(join(root, 'table.csv'), 'name,size\nApple,3\n');
  await writeFile(join(root, 'settings.json'), '{}');
  await writeFile(join(root, 'config.toml'), 'enabled = true');
  await writeFile(join(root, 'track.mp3'), 'audio');
  await writeFile(join(root, 'clip.mp4'), 'video');
  await writeFile(join(root, 'blank'), '');
  await writeFile(join(root, hostile), 'x');
  await utimes(join(root, 'Apple.txt'), new Date('2024-01-01Z'), new Date('2024-01-01Z'));
  await utimes(join(root, 'beta.bin'), new Date('2025-01-01Z'), new Date('2025-01-01Z'));
  const target = process.platform === 'darwin' ? 'aarch64-apple-darwin' : 'x86_64-unknown-linux-gnu';
  const binary = process.env.SAZANKA_BIN || resolve(`target/${target}/release/sazanka`);
  server = spawn(binary, ['serve', '--document-root', root, '--enable-index', '--bind-host', '127.0.0.1', '--bind-port', '0', '--json'], { stdio: ['ignore', 'ignore'] });
  base = await new Promise((accept, reject) => {
    let pending = '';
    const watchdog = setTimeout(() => reject(new Error('server did not become ready')), 10_000);
    server.once('error', reject);
    server.stderr.on('data', bytes => {
      pending += bytes;
      const lines = pending.split('\n');
      pending = lines.pop();
      for (const line of lines) {
        const diagnostic = JSON.parse(line);
        if (diagnostic.event === 'serving') {
          clearTimeout(watchdog);
          accept(`http://${diagnostic.listen_addr}`);
        }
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

test('column headers sort both directions with Lucide icons and keyboard access', async ({ page }) => {
  const fetched = [];
  const errors = [];
  page.on('request', request => fetched.push(request.url()));
  page.on('pageerror', error => errors.push(error.message));
  await page.goto(base);
  await page.evaluate(() => document.fonts.ready);
  const rows = page.locator('#entries > tr');
  expect(await rows.evaluateAll(nodes => nodes.slice(0, 2).map(node => node.dataset.name))).toEqual(['downloads', 'empty']);
  await expect(page.getByRole('columnheader', { name: 'Name' })).toHaveAttribute('aria-sort', 'ascending');
  await expect(page.getByRole('button', { name: 'Name', exact: true }).locator('svg.lucide-chevron-up')).toBeVisible();
  await expect(page.getByRole('searchbox')).toHaveCount(0);
  await expect(page.getByText('A place for your files')).toHaveCount(0);
  await expect(page.getByText('served by sazanka.rs', { exact: true })).toHaveCount(0);
  await expect(page).toHaveTitle('Home');
  await expect(page.getByRole('columnheader')).toHaveText(['Name', 'Size', 'Modified', '']);
  for (const [name, icon] of [
    ['downloads', 'folder'], ['Apple.txt', 'file-text'], ['image.custom', 'file-image'],
    ['main.rs', 'file-code-corner'], ['bundle.zip', 'file-archive'], ['table.csv', 'file-spreadsheet'],
    ['settings.json', 'file-braces'], ['config.toml', 'file-cog'], ['track.mp3', 'file-music'],
    ['clip.mp4', 'file-video-camera'], ['mystery.zzznotknown', 'file-question-mark'], ['blank', 'file'],
  ]) {
    await expect(page.locator(`tr[data-name="${name}"] svg.lucide-${icon}`)).toBeVisible();
  }
  const home = page.getByRole('navigation', { name: 'Breadcrumb' }).getByRole('link', { name: 'Home', exact: true });
  await expect(home.locator('svg.lucide-house')).toBeVisible();
  expect(await page.getByRole('region', { name: 'Directory contents' }).evaluate(el => getComputedStyle(el).borderRadius)).toBe('6px');
  const gaps = await page.locator('button[data-sort]').evaluateAll(nodes => nodes.map(node => getComputedStyle(node).columnGap));
  expect(gaps.every(gap => gap === '8px')).toBe(true);
  const sizes = await page.locator('svg.lucide:visible').evaluateAll(nodes => nodes.map(node => ({ width: getComputedStyle(node).width, height: getComputedStyle(node).height })));
  expect(sizes.every(size => size.width === '14px' && size.height === '14px')).toBe(true);
  const textSizes = await page.locator('body, nav, th, td, button, footer').evaluateAll(nodes => nodes.map(node => getComputedStyle(node).fontSize));
  expect(textSizes.every(size => size === '14px')).toBe(true);
  const active = page.getByRole('button', { name: 'Name', exact: true }).locator('.sort-up');
  const activeColor = await active.evaluate(el => getComputedStyle(el).color);
  const neutralColor = await page.getByRole('button', { name: 'Size', exact: true }).locator('.sort-neutral').evaluate(el => getComputedStyle(el).color);
  expect(activeColor).not.toBe(neutralColor);
  expect(await active.evaluate(el => getComputedStyle(el).borderRadius)).not.toBe('0px');
  for (const name of ['Size', 'Modified', 'Name']) {
    const button = page.getByRole('button', { name, exact: true });
    await button.click();
    await expect(page.getByRole('columnheader', { name })).toHaveAttribute('aria-sort', 'ascending');
    const before = await rows.evaluateAll(nodes => nodes.map(node => node.dataset.name));
    await button.click();
    await expect(page.getByRole('columnheader', { name })).toHaveAttribute('aria-sort', 'descending');
    await expect(button.locator('svg.lucide-chevron-down')).toBeVisible();
    expect(await button.locator('svg.lucide-chevron-down').evaluate(el => getComputedStyle(el).color)).toBe(activeColor);
    const after = await rows.evaluateAll(nodes => nodes.map(node => node.dataset.name));
    expect(after.slice(2)).toEqual(before.slice(2).reverse());
    await expect(rows.nth(0)).toHaveAttribute('data-directory', 'true');
  }
  const name = page.getByRole('button', { name: 'Name', exact: true });
  await name.focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  expect(await name.evaluate(el => getComputedStyle(el).outlineStyle)).not.toBe('none');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('columnheader', { name: 'Name' })).toHaveAttribute('aria-sort', 'ascending');
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: 'Size', exact: true })).toBeFocused();
  await expect(page.locator('#entries img')).toHaveCount(0);
  expect(await page.locator('body').evaluate(el => getComputedStyle(el).fontFamily)).toMatch(/^"IBM Plex Mono"/);
  const fonts = await page.evaluate(() => [...document.fonts].map(font => ({ family: font.family.replaceAll(/["']/g, ''), status: font.status })));
  expect(fonts).toContainEqual({ family: 'IBM Plex Mono', status: 'loaded' });
  expect(fetched.every(url => url.startsWith(base) || url.startsWith('data:'))).toBe(true);
  expect(errors).toEqual([]);
});

test('breadcrumbs, parent navigation and empty state', async ({ page }) => {
  await page.goto(base);
  await page.locator('#entries a').filter({ hasText: 'downloads' }).click();
  await page.evaluate(() => document.fonts.ready);
  await expect(page.getByRole('link', { name: '日本語 + file.txt', exact: true })).toBeVisible();
  const fallbackFonts = await page.evaluate(() => [...document.fonts].map(font => ({ family: font.family.replaceAll(/["']/g, ''), status: font.status })));
  expect(fallbackFonts).toContainEqual({ family: 'IBM Plex Sans JP', status: 'loaded' });
  await expect(page.getByRole('navigation', { name: 'Breadcrumb' }).getByRole('link', { name: 'downloads' })).toHaveAttribute('aria-current', 'page');
  await expect(page).toHaveTitle('Home > downloads');
  await page.locator('#entries a').filter({ hasText: 'nested & 日本語' }).click();
  await expect(page).toHaveTitle('Home > downloads > nested & 日本語');
  await page.getByRole('link', { name: 'Parent directory' }).click();
  const href = await page.getByRole('link', { name: '日本語 + file.txt', exact: true }).getAttribute('href');
  expect(href).toContain('%E6%97%A5');
  await expect(page.getByRole('link', { name: 'Parent directory' })).toHaveText('..');
  await page.getByRole('link', { name: 'Parent directory' }).click();
  await page.locator('#entries a').filter({ hasText: 'empty' }).click();
  await expect(page.getByText('This directory is empty.')).toBeVisible();
});

for (const javaScriptEnabled of [true, false]) {
  test(`long breadcrumbs fit mobile with JavaScript ${javaScriptEnabled ? 'enabled' : 'disabled'}`, async ({ browser }, info) => {
    const context = await browser.newContext({ javaScriptEnabled, viewport: { width: 390, height: 900 } });
    const page = await context.newPage();
    await page.goto(`${base}/downloads/${encodeURIComponent(longName)}/${encodeURIComponent(longJapaneseName)}/`);
    await page.evaluate(() => document.fonts.ready);
    const breadcrumbs = page.getByRole('navigation', { name: 'Breadcrumb' });
    await expect(breadcrumbs.getByRole('link', { name: longName, exact: true })).toHaveText(longName);
    await expect(breadcrumbs.getByRole('link', { name: longJapaneseName, exact: true })).toHaveText(longJapaneseName);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    const bounds = await breadcrumbs.locator('a').evaluateAll(nodes => nodes.map(node => {
      const bounds = node.getBoundingClientRect();
      return bounds.left >= 0 && bounds.right <= innerWidth;
    }));
    expect(bounds.every(Boolean)).toBe(true);
    expect(await page.getByRole('region', { name: 'File list' }).evaluate(el => getComputedStyle(el).overflowX)).toBe('auto');
    await page.screenshot({ path: info.outputPath('long-breadcrumbs.png'), fullPage: true });
    await breadcrumbs.getByRole('link', { name: 'Home', exact: true }).click();
    await expect(page).toHaveURL(`${base}/`);
    await context.close();
  });
}

test('Modified preserves subsecond instants and exact nanosecond ordering', async ({ page }) => {
  await page.goto(`${base}/downloads/precision/`);
  const rows = page.locator('#entries > tr[data-name]');
  const names = () => rows.evaluateAll(nodes => nodes.map(node => node.dataset.name));
  const modified = page.getByRole('button', { name: 'Modified', exact: true });
  await modified.click();
  expect(await names()).toEqual(['m-tie.txt', 'z-old.txt', 'a-new.txt']);
  await modified.click();
  expect(await names()).toEqual(['a-new.txt', 'z-old.txt', 'm-tie.txt']);
  // Adjacent epoch nanoseconds would collapse to one value if coerced to Number.
  await rows.evaluateAll(nodes => {
    for (const row of nodes) {
      row.dataset.modified = row.dataset.name === 'a-new.txt' ? '1704067200000000001' : '1704067200000000000';
    }
  });
  await modified.click();
  expect(await names()).toEqual(['m-tie.txt', 'z-old.txt', 'a-new.txt']);
  await modified.click();
  expect(await names()).toEqual(['a-new.txt', 'z-old.txt', 'm-tie.txt']);
});

for (const colorScheme of ['light', 'dark']) {
  for (const width of [390, 1280]) {
    test(`render ${colorScheme} at ${width}px`, async ({ browser }, info) => {
      const context = await browser.newContext({ colorScheme, viewport: { width, height: 900 } });
      const page = await context.newPage();
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      await page.goto(base);
      await expect(page.getByRole('heading', { name: 'Files in /', exact: true })).toBeVisible();
      const headings = await page.locator('th, th button, th button > span:first-child').evaluateAll(nodes => nodes.map(node => ({ size: getComputedStyle(node).fontSize, weight: getComputedStyle(node).fontWeight })));
      expect(headings.every(({ size, weight }) => size === '14px' && weight === '400')).toBe(true);
      const backgrounds = await page.locator('button[data-sort] > span:not(:first-child)').evaluateAll(nodes => nodes.map(node => getComputedStyle(node).backgroundColor));
      expect(backgrounds.every(color => color === 'rgba(0, 0, 0, 0)')).toBe(true);
      const activeColor = await page.locator('svg.lucide-chevron-up:visible').evaluate(el => getComputedStyle(el).color);
      const neutralColor = await page.locator('svg.lucide-chevrons-up-down:visible').first().evaluate(el => getComputedStyle(el).color);
      expect(activeColor).not.toBe(neutralColor);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      expect(errors).toEqual([]);
      await page.screenshot({ path: info.outputPath(`${colorScheme}-${width}.png`), fullPage: true });
      await context.close();
    });
  }
}

test('navigation and initial ordering work without JavaScript', async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto(base);
  await expect(page).toHaveTitle('Home');
  await expect(page.getByRole('button', { name: 'Name', exact: true })).toBeDisabled();
  const modified = page.locator('tr[data-name="Apple.txt"] time');
  await expect(modified).toHaveAttribute('datetime', '2024-01-01T00:00:00Z');
  await expect(modified).toHaveText('2024-01-01 00:00 UTC');
  await expect(page.locator('#entries > tr').nth(0)).toHaveAttribute('data-name', 'downloads');
  await expect(page.locator('tr[data-name="image.custom"] svg.lucide-file-image')).toBeVisible();
  await expect(page.locator('tr[data-name="mystery.zzznotknown"] svg.lucide-file-question-mark')).toBeVisible();
  await page.locator('#entries a').filter({ hasText: 'downloads' }).click();
  await expect(page).toHaveTitle('Home > downloads');
  await expect(page.locator('#entries > tr').nth(0)).toHaveAttribute('data-parent', 'true');
  await expect(page.getByRole('link', { name: 'Parent directory' })).toHaveText('..');
  const parentLink = page.getByRole('link', { name: 'Parent directory' });
  await parentLink.focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  expect(await parentLink.evaluate(el => getComputedStyle(el, '::after').outlineStyle)).not.toBe('none');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(`${base}/`);
  await context.close();
});

for (const [timezoneId, expected] of [['Asia/Tokyo', '01/01/2024, 09:00'], ['America/Los_Angeles', '31/12/2023, 16:00']]) {
  test(`Modified uses browser local time in ${timezoneId}`, async ({ browser }) => {
    const context = await browser.newContext({ timezoneId, locale: 'en-GB' });
    const page = await context.newPage();
    await page.goto(base);
    const modified = page.locator('tr[data-name="Apple.txt"] time');
    await expect(modified).toHaveText(expected);
    await expect(modified).toHaveAttribute('datetime', '2024-01-01T00:00:00Z');
    await expect(modified).toHaveAttribute('title', timezoneId);
    await page.getByRole('button', { name: 'Modified', exact: true }).click();
    const names = await page.locator('#entries > tr').evaluateAll(rows => rows.slice(2).map(row => row.dataset.name));
    expect(names.indexOf('Apple.txt')).toBeLessThan(names.indexOf('beta.bin'));
    await context.close();
  });
}

for (const width of [390, 1280]) {
  for (const javaScriptEnabled of [true, false]) {
    test(`whole rows navigate at ${width}px with JavaScript ${javaScriptEnabled ? 'enabled' : 'disabled'}`, async ({ browser }, info) => {
      const context = await browser.newContext({ javaScriptEnabled, viewport: { width, height: 900 } });
      const page = await context.newPage();
      await page.goto(base);
      await expect(page.locator('[data-parent]')).toHaveCount(0);
      const directory = page.locator('tr[data-name="downloads"]');
      await directory.locator('td').nth(1).scrollIntoViewIfNeeded();
      const sizeCell = await directory.locator('td').nth(1).boundingBox();
      await page.mouse.click(sizeCell.x + 2, sizeCell.y + sizeCell.height / 2);
      await expect(page).toHaveURL(`${base}/downloads/`);
      await expect(page.getByRole('link', { name: 'Parent directory' })).toHaveText('..');
      await expect(page.getByRole('link', { name: 'Parent directory' })).toHaveAttribute('href', '/');
      if (javaScriptEnabled) {
        await page.screenshot({ path: info.outputPath('nested.png'), fullPage: true });
        for (const name of ['Name', 'Size', 'Modified']) {
          for (let direction = 0; direction < 2; direction++) {
            const header = page.getByRole('columnheader', { name, exact: true });
            await header.scrollIntoViewIfNeeded();
            await header.evaluate((cell, end) => {
              const scroll = document.getElementById('file-list-scroll');
              const bounds = cell.getBoundingClientRect();
              const frame = scroll.getBoundingClientRect();
              scroll.scrollLeft += end ? bounds.right - frame.right : bounds.left - frame.left;
            }, Boolean(direction));
            const before = await header.getAttribute('aria-sort');
            const bounds = await header.boundingBox();
            await page.mouse.click(
              bounds.x + (direction ? bounds.width - 2 : 2),
              bounds.y + (direction ? bounds.height - 2 : 2),
            );
            await expect(header).toHaveAttribute('aria-sort', before === 'ascending' ? 'descending' : 'ascending');
            await expect(page.locator('#entries > tr').nth(0)).toHaveAttribute('data-parent', 'true');
            await expect(page.locator('#actions > tr').nth(0)).toHaveAttribute('id', 'preview-action-parent');
          }
        }
      }
      await page.locator('tr[data-parent] td').last().scrollIntoViewIfNeeded();
      const parent = await page.locator('tr[data-parent]').boundingBox();
      await page.mouse.click(parent.x + parent.width - 2, parent.y + 2);
      await expect(page).toHaveURL(`${base}/`);
      const modified = page.locator('tr[data-name="Apple.txt"] td').nth(2);
      await modified.scrollIntoViewIfNeeded();
      const modifiedCell = await modified.boundingBox();
      await page.mouse.click(modifiedCell.x + modifiedCell.width - 2, modifiedCell.y + modifiedCell.height - 2);
      await expect(page).toHaveURL(`${base}/Apple.txt`);
      await expect(page.locator('body')).toHaveText('abc');
      await context.close();
    });
  }
}
