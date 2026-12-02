import { mkdirSync, copyFileSync, readFileSync, appendFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
mkdirSync('.generated', { recursive: true });
mkdirSync('.generated/icons', { recursive: true });
execFileSync('node_modules/.bin/tailwindcss', ['-i', 'web/input.css', '-o', '.generated/index.css', '--minify'], { stdio: 'inherit' });
appendFileSync('.generated/index.css', `\n/*\n${readFileSync('assets/tailwind-LICENSE', 'utf8')}*/\n`);
appendFileSync('.generated/index.css', `\n/* Lucide icons\n${readFileSync('assets/lucide-LICENSE', 'utf8')}*/\n`);
for (const notice of ['assets/hayro-fonts-LICENSE', 'assets/hayro-icc-LICENSE']) {
  appendFileSync('.generated/index.css', `\n/* PDF rendering assets\n${readFileSync(notice, 'utf8')}*/\n`);
}
for (const icon of [
  'chevrons-up-down', 'house', 'folder', 'file', 'chevron-up', 'chevron-down', 'arrow-up-left', 'chevron-right',
  'file-image', 'file-music', 'file-video-camera', 'file-archive', 'file-code-corner', 'file-braces', 'file-cog',
  'file-text', 'file-spreadsheet', 'file-chart-column', 'file-type-corner', 'file-database', 'file-terminal', 'file-question-mark', 'search', 'x',
]) {
  copyFileSync(`node_modules/lucide-static/icons/${icon}.svg`, `.generated/icons/${icon}.svg`);
}
copyFileSync('web/index.js', '.generated/index.js');
for (const script of ['web/table.js', 'web/preview.js']) {
  appendFileSync('.generated/index.js', `\n${readFileSync(script, 'utf8')}`);
}

const fontFamilies = [
  ['IBM Plex Mono', 'node_modules/@ibm/plex-mono/fonts/complete/woff2/IBMPlexMono'],
  ['IBM Plex Sans JP', 'node_modules/@ibm/plex-sans-jp/fonts/complete/woff2/hinted/IBMPlexSansJP'],
];
for (const [family, source] of fontFamilies) {
  for (const [face, weight] of [['Regular', 400], ['Medium', 500]]) {
    const font = readFileSync(`${source}-${face}.woff2`);
    appendFileSync('.generated/index.css', `\n@font-face{font-family:"${family}";font-style:normal;font-weight:${weight};font-display:swap;src:url(data:font/woff2;base64,${font.toString('base64')}) format("woff2")}\n`);
  }
}
appendFileSync('.generated/index.css', `\n/* IBM Plex fonts\n${readFileSync('assets/ibm-plex-LICENSE.txt', 'utf8').replaceAll('\r\n', '\n')}*/\n`);
