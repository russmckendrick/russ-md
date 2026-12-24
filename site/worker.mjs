const releases = 'https://github.com/russmckendrick/russ-md/releases';
const cacheKey = 'https://russ.md/.cache/latest-image';
const interval = 300_000;

export async function latest(cache, request = fetch) {
  const hit = await cache.match(cacheKey);
  const previous = hit && await hit.json();
  if (previous && Date.now() - previous.checked < interval) return previous.version;

  let version = previous?.version;
  try {
    // Inspect GitHub's public redirects without downloading the disk image.
    const options = {
      method: 'HEAD', redirect: 'manual', signal: AbortSignal.timeout(3500),
      headers: {'User-Agent': 'russ.md'},
    };
    const response = await request(releases + '/latest', options);
    const tag = response.headers.get('Location')?.split('/').pop();
    const match = /^v(\d+\.\d+\.\d+)$/.exec(tag);
    if (!match) throw new Error('No release redirect, HTTP ' + response.status);
    const image = await request(`${releases}/download/${tag}/Russ.MD-${match[1]}-arm64.dmg`, options);
    if (!image.ok && !(image.status === 302 && image.headers.has('Location'))) {
      throw new Error('No Mac disk image, HTTP ' + image.status);
    }
    version = match[1];
  } catch (error) {
    console.warn('Keeping the previous release', error.message);
  }

  // Retain the last good version through outages. Cache failures briefly too.
  await cache.put(cacheKey, Response.json({version, checked: Date.now()}, {
    headers: {'Cache-Control': 'public, max-age=86400'},
  })).catch(error => console.warn(error.message));
  return version;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname !== '/' || !['GET', 'HEAD'].includes(request.method)) {
      return env.ASSETS.fetch(request);
    }
    // A conditional request for the static asset could return a stale 304.
    const [asset, version] = await Promise.all([
      env.ASSETS.fetch(new Request(url.origin + '/')),
      latest(caches.default).catch(() => undefined),
    ]);
    if (!asset.ok) return asset;
    const html = await asset.text();
    const fallback = html.match(/releases\/tag\/v(\d+\.\d+\.\d+)/)[1];
    const headers = new Headers(asset.headers);
    for (const name of ['etag', 'last-modified', 'content-length', 'content-encoding']) headers.delete(name);
    headers.set('Cache-Control', 'no-store');
    headers.set('X-Release-Source', version ? 'github' : 'build');
    // Only the live downloads and version label change. The guide points at built pages.
    const current = version || fallback;
    const disk = v => `${releases}/download/v${v}/Russ.MD-${v}-arm64.dmg`;
    const label = v => `${releases}/tag/v${v}">v${v}`;
    const page = html.replaceAll(disk(fallback), disk(current)).replace(label(fallback), label(current));
    return new Response(request.method === 'HEAD' ? null : page, {headers});
  },
};
