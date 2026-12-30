// Render the link preview and both profile banners for review under target/social-artwork.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { width, height, levels, links, notes, point, bowed } from '../site/src/atlas.mjs';

const chrome = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const artwork = new URL('../assets/brand/website/', import.meta.url);
const out = new URL('../target/social-artwork/', import.meta.url);
mkdirSync(out, { recursive: true });

function render(name, page, w, h) {
  const path = fileURLToPath(new URL(name + '.png', out));
  execFileSync(chrome, [
    '--headless=new', '--disable-background-networking', '--no-first-run', '--hide-scrollbars',
    '--user-data-dir=' + fileURLToPath(new URL('chrome', out)), '--force-device-scale-factor=1',
    '--window-size=' + w + ',' + h, '--screenshot=' + path, page.href,
  ]);
  const png = readFileSync(path);
  if (png.readUInt32BE(16) !== w || png.readUInt32BE(20) !== h) throw new Error('Wrong size for ' + path);
}

// Keep the notes, paths and contours in step with the interactive map in Notebook.astro.
function banner(dark) {
  const colours = dark
    ? { service:'#50baff', telemetry:'#bb97ff', plans:'#ff799d' }
    : { service:'#0074d9', telemetry:'#7844df', plans:'#dd355d' };
  const mark = new URL(dark ? 'wordmark-dark.svg' : 'wordmark.svg', artwork);
  return `<!doctype html>
<html lang="en-GB">
<meta charset="utf-8">
<title>Russ.MD social banner</title>
<style>
  body {
    margin:0; height:100vh; overflow:hidden; font-family:-apple-system,BlinkMacSystemFont,"Helvetica Neue",sans-serif;
    background:${dark ? 'linear-gradient(115deg,#16203c,#0e1627 42%,#202f50)' : 'linear-gradient(120deg,#f0f7ff,#fff 36%,#e0eaff)'};
    color:${dark ? '#f1f2f5' : '#1c2026'};
  }
  header { position:absolute; left:238px; top:47%; transform:translateY(-50%) }
  img { display:block; width:470px }
  p { margin:18px 0 0 9px; font-size:40px; font-weight:500; line-height:1.25; letter-spacing:-1.3px; color:${dark ? '#dbe7fb' : '#283d58'} }
  svg { position:absolute; right:96px; top:50%; transform:translateY(-50%); width:580px; overflow:visible }
  text { font-size:17px; font-weight:650; text-anchor:middle; fill:currentColor; paint-order:stroke;
	 stroke:${dark ? '#182137' : '#f4f8ff'}; stroke-width:5; stroke-linejoin:round }
</style>
<header>
  <img src="${mark.href}" alt="Russ.MD">
  <p>See how notes connect</p>
</header>
<svg viewBox="0 0 ${width} ${height}" fill="none">
  <defs>${Object.entries(colours).map(([folder, colour]) => `
    <radialGradient id="${folder}">
      <stop stop-color="${colour}" stop-opacity=".32"/>
      <stop offset="1" stop-color="${colour}" stop-opacity="0"/>
    </radialGradient>`).join('')}
  </defs>
  ${notes.map(note => `<circle cx="${point(note)[0]}" cy="${point(note)[1]}" r="105" fill="url(#${note.folder})"/>`).join('')}
  <g style="filter:${dark ? 'brightness(1.9) saturate(.85)' : 'none'}" stroke-width=".9">
    ${levels.map(({opacity, paths}) => `<g opacity="${opacity * .84}">
      ${paths.map(({colour, d}) => `<path stroke="${colour}" d="${d}"/>`).join('')}
    </g>`).join('')}
  </g>
  <g stroke="${dark ? '#e5eaff' : '#304769'}" stroke-opacity=".71" stroke-width="1.7">
    ${links.map(link => `<path d="${bowed(link)}"/>`).join('')}
  </g>
  ${notes.map(note => `<g transform="translate(${point(note).join(' ')})">
    <circle r="9.5" fill="${colours[note.folder]}" stroke="white" stroke-width="2.5"/>
    <text y="${note.at[1] < 50 ? -18 : 32}">${note.title}</text>
  </g>`).join('')}
</svg>
</html>`;
}

render('social-card', new URL('social-card.html', artwork), 1200, 630);
for (const mode of ['light', 'dark']) {
  const name = 'social-banner-' + mode;
  const page = new URL(name + '.html', out);
  writeFileSync(page, banner(mode === 'dark'));
  render(name, page, 1500, 500);
}
