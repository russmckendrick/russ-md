import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import worker from './worker.mjs';

test('a published image updates both downloads and the version, including without browser scripting', async t => {
  const template = await readFile(new URL('../target/site/index.html', import.meta.url), 'utf8');
  const fallback = template.match(/releases\/tag\/v(\d+\.\d+\.\d+)/)[1];
  const env = {ASSETS: {fetch: () => new Response(template.replaceAll(fallback, '0.0.2'))}};
  let hit;
  globalThis.caches = {default: {
    match: async () => hit?.clone(),
    put: async (_, value) => { hit = value; },
  }};
  let now = Date.now();
  t.mock.method(Date, 'now', () => now);
  const read = async () => (await worker.fetch(new Request('https://russ.md/'), env)).text();
  const base = 'https://github.com/russmckendrick/russ-md/releases';
  let version = '1.2.3';
  let uploaded = false;
  const github = t.mock.method(globalThis, 'fetch', async url => {
    if (url === base + '/latest') return Response.redirect(base + '/tag/v' + version);
    if (uploaded && url === base + '/download/v1.2.3/Russ.MD-1.2.3-arm64.dmg') {
      return Response.redirect('https://release-assets.githubusercontent.com/example');
    }
    return new Response(null, {status: 404});
  });
  assert.match(await read(), /v0\.0\.2/);
  uploaded = true;
  await read();
  assert.equal(github.mock.callCount(), 2);
  now += 300001;
  const html = await read();
  assert.equal(html.split('releases/download/v1.2.3/Russ.MD-1.2.3-arm64.dmg').length - 1, 2);
  assert.ok(html.includes('releases/tag/v1.2.3">v1.2.3'));
  assert.ok(html.includes('/guide/releases/0.0.2'));
  assert.ok(!html.includes('download/v0.0.2'));
  now += 300001;
  version = '2.0.0';
  assert.match(await read(), /v1\.2\.3/);
  now += 300001;
  github.mock.mockImplementation(async () => new Response(null, {status: 503}));
  assert.match(await read(), /v1\.2\.3/);
});
