import {Script} from 'node:vm';
import test from 'node:test';
import {tools} from '../target/site-build/src/tools/tools.js';
import assert from 'node:assert/strict';
import {readFileSync, statSync} from 'node:fs';
import {sample} from './public/walk.mjs';
import {published, requireLatest} from './releases.mjs';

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
  const ids = Array.from(html.matchAll(/\sid="([^"]+)"/g), match => match[1]);
  assert.deepEqual(ids.filter((id, i) => ids.indexOf(id) !== i), []);
  const cards = Array.from(html.matchAll(/class="card" aria-controls="([^"]+)"/g), match => match[1]);
  assert.ok(cards.length > 1);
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

test('only the diagram page may run WebAssembly, under a policy that is otherwise the same', () => {
  const policies = [...readFileSync('target/site/_headers', 'utf8').matchAll(/^(\/\S*)\n(?:  .*\n)*?  Content-Security-Policy: (.*)$/gm)];
  assert.deepEqual(policies.map(([, path]) => path), ['/*', '/tools/diagrams']);
  assert.ok(!policies[0][2].includes('wasm'));
  assert.equal(policies[1][2].replace(" 'wasm-unsafe-eval'", ''), policies[0][2]);
});

test('the closed cover lies above every sheet of the notebook', () => {
  const sheets = readFileSync('site/public/site.js', 'utf8').match(/\/ notes\.length \* ([\d.]+) \+ 'px'/);
  const cover = readFileSync('site/public/style.css', 'utf8').match(/\n\.cover \{[^}]*translateZ\(([\d.]+)px\)/);
  assert.ok(Number(sheets[1]) < Number(cover[1]), `${sheets[1]}px of sheets under a cover at ${cover[1]}px`);
});

test('the example respects read, append and editing permissions', () => {
  const {tasks, reply} = sample();
  assert.match(reply('When is low tide?', 'off'), /off/);
  assert.match(reply('When is low tide?', 'read'), /11:20/);
  reply('Add sunscreen', 'read');
  assert.equal(tasks.length, 2);
  reply('Add sunscreen', 'add');
  reply('Add sunscreen', 'add');
  assert.equal(tasks.length, 3);
  reply('Tick camera', 'add');
  assert.equal(tasks[0].done, false);
  reply('Tick camera', 'edit');
  assert.equal(tasks[0].done, true);
  assert.doesNotMatch(reply('What’s left?', 'read'), /camera/);
  reply('Untick camera', 'edit');
  assert.equal(tasks[0].done, false);
  assert.match(reply('Open my diary', 'edit'), /private/);
  assert.match(reply('Delete Saturday.md', 'edit'), /can’t delete/);
  assert.equal(sample().tasks.length, 2);
});

test('the tool switcher links every tool and marks only the current page', () => {
  const paths = ['/tools', ...tools.map(tool => '/tools/' + tool.id)];
  for (const path of paths) {
    const html = readFileSync('target/site' + path + '.html', 'utf8');
    const nav = html.match(/<nav aria-label="Tools">([\s\S]*?)<\/nav>/)[1];
    const links = [...nav.matchAll(/<a href="([^"]+)"([^>]*)>/g)];
    assert.deepEqual(links.map(link => link[1]), paths);
    assert.deepEqual(links.filter(link => link[2].includes('aria-current="page"')).map(link => link[1]), [path]);
  }
});
