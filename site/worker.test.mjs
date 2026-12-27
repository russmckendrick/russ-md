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

test('a film is sent in the parts a browser asks for, and whole when it asks for no part', async () => {
  const film = Uint8Array.from({length: 1000}, (_, i) => i % 251);
  const env = {ASSETS: {fetch: async () => new Response(film, {headers: {
    'Content-Type': 'video/mp4', 'Content-Length': '1000', ETag: '"one"', 'X-Frame-Options': 'DENY',
  }})}};
  const ask = (headers, method = 'GET') =>
    worker.fetch(new Request('https://russ.md/images/app-tour-light.mp4', {headers, method}), env);
  for (const [range, start, end] of [['bytes=0-1', 0, 1], ['bytes=990-', 990, 999], ['bytes=500-5000', 500, 999]]) {
    const reply = await ask({Range: range});
    assert.equal(reply.status, 206, range);
    assert.equal(reply.headers.get('Content-Range'), `bytes ${start}-${end}/1000`);
    assert.equal(reply.headers.get('Content-Type'), 'video/mp4');
    assert.equal(reply.headers.get('X-Frame-Options'), 'DENY');
    assert.deepEqual(new Uint8Array(await reply.arrayBuffer()), film.slice(start, end + 1));
  }
  const beyond = await ask({Range: 'bytes=1000-'});
  assert.equal(beyond.status, 416);
  assert.equal(beyond.headers.get('Content-Range'), 'bytes */1000');
  assert.equal((await ask({Range: 'bytes=0-9', 'If-Range': '"one"'})).status, 206);
  for (const whole of [{}, {Range: 'bytes=-5'}, {Range: 'bytes=0-9', 'If-Range': '"two"'}]) {
    const reply = await ask(whole);
    assert.equal(reply.status, 200);
    assert.equal((await reply.arrayBuffer()).byteLength, 1000);
  }
  assert.equal((await ask({Range: 'bytes=0-1'}, 'HEAD')).status, 200);
});
