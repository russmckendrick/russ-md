import {Script} from 'node:vm';
import {gzipSync} from 'node:zlib';
import test from 'node:test';
import {tools} from '../target/site-build/src/tools/tools.js';
import assert from 'node:assert/strict';
import {readFileSync, statSync} from 'node:fs';
import {sample} from './public/release-demo.mjs';
import {published, requireLatest} from './releases.mjs';
import {levels, links, notes} from './src/atlas.mjs';

test('only published releases with a complete Mac image appear in the guide', () => {
  const entry = {tag_name:'v1.2.3', published_at:'2026-12-20T12:00:00Z',
    assets:[{name:'Russ.MD-1.2.3-arm64.dmg', state:'uploaded', size:1024}]};
  assert.deepEqual(published([entry, {...entry,draft:true}, {...entry,prerelease:true},
    {...entry,assets:[]}, {...entry,tag_name:'v1.2.4'}]).map(r => r.version), ['1.2.3']);
});

test('release builds require the tagged version and its uploaded checksum', () => {
  const current = {version:'1.2.3', checksum:true};
  assert.doesNotThrow(() => requireLatest([current], '1.2.3'));
  assert.throws(() => requireLatest([{...current, checksum:false}], '1.2.3'), /checksum/);
  assert.throws(() => requireLatest([current], '1.2.2'), /Refusing to deploy/);
  assert.throws(() => requireLatest([current], '1.2.4'), /Refusing to deploy/);
});

test('static pages have working internal links, section anchors and assets', () => {
  const pages = JSON.parse(readFileSync('target/site-build/src/guide.json'));
  const read = href => readFileSync('target/site' + (href === '/' ? '/index' : href) + '.html', 'utf8');
  for (const url of ['/', '/about', '/tools', ...tools.map(tool => '/tools/' + tool.id), ...pages.map(p => p.href)]) {
    const html = read(url);
    const header = html.match(/<header>([\s\S]*?)<\/header>/)[1];
    assert.match(header, /class="wordmark"[^>]*><svg/, url);
    assert.match(html, /<footer class="site-foot">[\s\S]*?class="wordmark"[^>]*><svg/, url);
    assert.doesNotMatch(html, /<img[^>]+src="\/(?:apple-touch-icon|icons\/icon-)/, url);
    assert.match(header, /class="wordmark-book"/, url);
    if (url === '/about' || url === '/guide' || url.startsWith('/guide/releases/')) {
      assert.match(html, /<h1[^>]*>[^<]*<span class="wordmark"[^>]*><svg/, url);
    }
    if (url !== '/') {
      const active = url === '/about' ? 'About' : url.startsWith('/tools') ? 'Tools' : url.startsWith('/guide/releases/') ? 'Releases' : 'Guide';
      assert.ok(header.includes('aria-current="page">' + active + '</a>'), url);
    }
    assert.doesNotMatch(html, /GUIDESHOT|class="diagram-error"|<script(?![^>]*src=)/, url);
    // The HTML guide deliberately names the picture element in inline code.
    assert.doesNotMatch(html.replaceAll('<code>&lt;picture&gt;</code>', ''), /&lt;picture&gt;/, url);
    // The policy in _headers blocks inline styles, which a plain local server does not show.
    assert.doesNotMatch(html, /<style|<[^>]*\sstyle=/, url);
    const says = name => html.match(new RegExp('<meta (?:property|name)="' + name + '" content="([^"]*)"'))?.[1];
    for (const name of ['og:title', 'og:description', 'description']) assert.ok(says(name)?.trim(), url + ' has no ' + name);
    assert.equal(says('og:url'), 'https://russ.md' + url);
    assert.equal(says('og:image'), 'https://russ.md/social-card.png');
    assert.equal(says('og:image:width'), '1200');
    assert.equal(says('og:image:height'), '630');
    assert.match(says('og:image:alt'), /Release\.md.*Search API/);
    assert.equal(says('twitter:card'), 'summary_large_image');
    assert.equal(says('twitter:image'), says('og:image'));
    assert.equal(says('twitter:image:alt'), says('og:image:alt'));
    for (const [,link] of html.matchAll(/(?:href|src)="([/#][^"]*)"/g)) {
      const [path,id] = link.split('#');
      if (path && path !== '/' && statSync('target/site' + path, {throwIfNoEntry:false})?.isFile()) continue;
      const destination = read(path || url);
      if (id) assert.ok(destination.includes('id="' + id + '"'), url + ' → ' + link);
    }
  }
  assert.match(read('/guide/daily-notes-and-capture'), /class="diagram"/);
  assert.match(read('/guide/getting-started'), /class="f">brew/);
});

test('the home page uses each id once and every sample link opens a page', () => {
  const html = readFileSync('target/site/index.html', 'utf8');
  assert.match(html, /<img src="\/icons\/graphite-default.svg"/);
  assert.doesNotMatch(html, /Contour previews|data-variant=|class="sketch"/);
  for (const position of ['top', 'bottom']) {
    assert.ok(html.includes('id="contour-' + position + '"'));
  }
  const ids = Array.from(html.matchAll(/\sid="([^"]+)"/g), match => match[1]);
  assert.deepEqual(ids.filter((id, i) => ids.indexOf(id) !== i), []);
  const cards = Array.from(html.matchAll(/class="link-row" aria-controls="([^"]+)"/g), match => match[1]);
  assert.equal(cards.length, 4);
  for (const id of cards) assert.ok(ids.includes(id), id);
});

test('the scripts of a page do not declare the same name twice', () => {
  // Plain scripts share one scope: a name declared in two of them stops the second altogether.
  for (const page of ['index', 'about', 'guide', 'tools']) {
    const html = readFileSync('target/site/' + page + '.html', 'utf8');
    const plain = Array.from(html.matchAll(/<script(?![^>]*type="module")[^>]*src="([^"]+)"/g), match => match[1]);
    assert.doesNotThrow(() => new Script(plain.map(src => readFileSync('target/site' + src, 'utf8')).join('\n;')), page);
  }
});

test('the picture a link is shown with is the size the pages say', () => {
  const png = readFileSync('target/site/social-card.png');
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1200, 630]);
  assert.ok(png.length < 600_000);
});

test('both Explore profile banners are 1500 by 500', () => {
  for (const mode of ['light', 'dark']) {
    const png = readFileSync(`assets/brand/website/social-banner-${mode}.png`);
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1500, 500]);
  }
});

test('only the diagram page may run WebAssembly, under a policy that is otherwise the same', () => {
  const policies = [...readFileSync('target/site/_headers', 'utf8').matchAll(/^(\/\S*)\n(?:  .*\n)*?  Content-Security-Policy: (.*)$/gm)];
  assert.deepEqual(policies.map(([, path]) => path), ['/*', '/tools/diagrams', '/images/terminal-tour-*']);
  const [every, diagrams, tour] = policies.map(([, , policy]) => policy);
  assert.ok(!every.includes('wasm'));
  assert.equal(diagrams.replace(" 'wasm-unsafe-eval'", ''), every);
  // The recording may move and use its own letters. It may not run or fetch anything.
  assert.match(tour, /^default-src 'none';/);
  assert.doesNotMatch(tour, /script|connect|https?:/);
});

test('the tour of the terminal version is there in both appearances, with a still for each', () => {
  const html = readFileSync('target/site/index.html', 'utf8');
  const [, width, height] = html.match(/terminal-light\.png" width="(\d+)" height="(\d+)"/).map(Number);
  for (const mode of ['light', 'dark']) {
    const svg = readFileSync(`target/site/images/terminal-tour-${mode}.svg`, 'utf8');
    assert.ok(svg.startsWith(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"`), mode);
    assert.match(svg, /@keyframes/);
    assert.match(svg, /prefers-reduced-motion/);
    assert.doesNotMatch(svg, /<script|\/Users\//);
    assert.ok(gzipSync(svg).length < 400_000, mode);
    const still = readFileSync(`target/site/images/terminal-${mode}.png`);
    assert.ok(Math.abs(still.readUInt32BE(16) / still.readUInt32BE(20) - width / height) < .01, mode);
  }
});

test('the tour of the app is there in both appearances, as long and as large as its still says', () => {
  const html = readFileSync('target/site/index.html', 'utf8');
  const [, width, height] = html.match(/app-tour-light\.png" width="(\d+)" height="(\d+)"/).map(Number);
  // Nothing plays or is fetched before the page asks for it, and never with sound.
  const [video] = html.match(/<video[^>]*>/);
  for (const has of ['muted', 'loop', 'playsinline', 'preload="none"', 'hidden']) assert.ok(video.includes(has), has);
  assert.doesNotMatch(video, /autoplay|src=/);
  const lengths = ['light', 'dark'].map(mode => {
    const film = readFileSync(`target/site/images/app-tour-${mode}.mp4`);
    // What a browser reads first is at the front, and one file is small enough to serve.
    assert.ok(film.indexOf('moov') < film.indexOf('mdat'), mode);
    assert.ok(film.length < 4_000_000, mode);
    assert.equal(film.indexOf('soun'), -1, mode);
    const still = readFileSync(`target/site/images/app-tour-${mode}.png`);
    assert.deepEqual([still.readUInt32BE(16), still.readUInt32BE(20)], [width, height], mode);
    const header = film.indexOf('mvhd') + 4;
    return film.readUInt32BE(header + 16) / film.readUInt32BE(header + 12);
  });
  assert.ok(lengths.every(length => length > 20 && length < 60), String(lengths));
  const settings = readFileSync('site/wrangler.jsonc', 'utf8');
  assert.ok(settings.includes('"/images/app-tour-*"'));
});

test('the notebook opens on Markdown and every shortcut has a page in reading order', () => {
  const html = readFileSync('target/site/index.html', 'utf8');
  assert.match(html, /<button class="hint" aria-controls="page"[^>]*>Open me<\/button>/);
  assert.doesNotMatch(html, /Draw your own diagram|low tide|walk to the coast|sunscreen|focaccia/i);
  assert.match(html, /Search API v1.8/);
  const buttons = html.split('class="example-pages"')[1].split('</div>')[0];
  const order = [...buttons.matchAll(/aria-controls="([^"]+)"/g)].map(match => match[1]);
  assert.deepEqual(order, ['markdown', 'daily', 'tasks', 'saved', 'explore', 'mermaid', 'versions', 'ai']);
  const pages = html.split('class="notes"')[1].split('class="turn"')[0];
  assert.deepEqual([...pages.matchAll(/<article id="([^"]+)"/g)].map(match => match[1]), order);
});

test('the notes on the map are where the ground is drawn for them', () => {
  const css = readFileSync('site/public/style.css', 'utf8');
  for (const {id, at} of notes) {
    assert(css.includes(`.map [data-note=${id}] { --left: ${at[0]}; --top: ${at[1]} }`), id);
  }
  assert(links.flat().every(id => notes.some(note => note.id === id)));
  // A line that goes nowhere is one the ground was not worked out for.
  assert(levels.length > 5 && levels.every(level => level.paths.length && !JSON.stringify(level).includes('NaN')));
});


test('the example respects read, append and editing permissions', () => {
  const {tasks, reply} = sample();
  assert.match(reply('When do we deploy?', 'off'), /off/);
  assert.match(reply('When do we deploy?', 'read'), /11:20/);
  reply('Add rollback test', 'read');
  assert.equal(tasks.length, 2);
  reply('Add rollback test', 'add');
  reply('Add rollback test', 'add');
  assert.equal(tasks.length, 3);
  reply('Tick smoke tests', 'add');
  assert.equal(tasks[0].done, false);
  reply('Tick smoke tests', 'edit');
  assert.equal(tasks[0].done, true);
  assert.doesNotMatch(reply('What’s left?', 'read'), /smoke tests/);
  reply('Untick smoke tests', 'edit');
  assert.equal(tasks[0].done, false);
  assert.match(reply('Open private logs', 'edit'), /private/);
  assert.match(reply('Delete Release.md', 'edit'), /can’t delete/);
  assert.equal(sample().tasks.length, 2);
});

test('the directory lists each editor once and each editor has a tool switcher', () => {
  const paths = ['/tools', ...tools.map(tool => '/tools/' + tool.id)];
  const directory = readFileSync('target/site/tools.html', 'utf8');
  const tiles = directory.match(/<nav class="tiles" aria-label="Markdown tools">([\s\S]*?)<\/nav>/)[1];
  assert.deepEqual([...tiles.matchAll(/href="([^"]+)"/g)].map(link => link[1]), paths.slice(1));
  assert.doesNotMatch(directory, /class="tool-index"/);
  assert.match(directory, /id="paste"/);
  for (const path of paths.slice(1)) {
    const html = readFileSync('target/site' + path + '.html', 'utf8');
    const nav = html.match(/<nav aria-label="Tools">([\s\S]*?)<\/nav>/)[1];
    const links = [...nav.matchAll(/<a href="([^"]+)"([^>]*)>/g)];
    assert.deepEqual(links.map(link => link[1]), paths);
    assert.deepEqual(links.filter(link => link[2].includes('aria-current="page"')).map(link => link[1]), [path]);
  }
});

test('the notebook reproduces the default Instructions.md with the standard folder names', () => {
  const rust = readFileSync('crates/core/src/assistant.rs', 'utf8');
  const template = rust.split('pub fn starting_instructions(')[1].split('format!(')[1].split('"')[1];
  const expected = template.replaceAll('\\\n', '').replace(/ +/g, ' ').replaceAll('\\n', ' ')
    .replaceAll('{folder}', 'AI').replaceAll('{daily}', 'Daily').replaceAll('{inbox}', 'Inbox')
    .replace(/[`#]/g, '').replace(/- /g, '').replace(/\s+/g, ' ').trim();
  const article = readFileSync('target/site/index.html', 'utf8').split('<article id="ai"')[1].split('</article>')[0];
  const actual = article.slice(article.indexOf('>') + 1).replace(/<\/?code>/g, '')
    .replace(/<[^>]+>/g, ' ').replaceAll('&#39;', "'").replace(/\s+/g, ' ').trim();
  assert.equal(actual, expected);
});

test('the header varies on load, avoids consecutive repeats and works without storage', () => {
  const script = new Script(readFileSync('target/site/scenes.js', 'utf8'));
  function load(random, previous) {
    const root = {dataset:{}, classList:{toggle() {}}, style:{setProperty() {}}};
    const document = {documentElement:root, querySelector:() => ({content:''}), addEventListener() {}};
    const sessionStorage = {getItem:() => previous, setItem:(_, name) => assert.equal(name, root.dataset.variant)};
    script.runInNewContext({document, navigator:{userAgent:''}, visualViewport:null,
      addEventListener() {}, IntersectionObserver:class {}, Math:{floor:Math.floor, random:() => random},
      sessionStorage:previous === null ? undefined : sessionStorage});
    return root.dataset.variant;
  }
  const names = [0, .5, .99].map(n => load(n));
  assert.deepEqual(names, ['contour','tide','prism']);
  for (const previous of names) {
    for (const n of [0,.99]) assert.notEqual(load(n, previous), previous);
  }
  assert.equal(load(.5, null), 'tide');
});
