// Keep the public guide and the download fallback on the same complete release.
export function published(releases) {
  return releases.flatMap(({ tag_name, draft, prerelease, published_at, assets }) => {
    const version = /^v(\d+\.\d+\.\d+)$/.exec(tag_name)?.[1];
    if (!version || draft || prerelease || !published_at) return [];
    const name = 'Russ.MD-' + version + '-arm64.dmg';
    const uploaded = file => assets.find(a => a.name === file && a.state === 'uploaded' && a.size > 0);
    const image = uploaded(name);
    if (!image) return [];
    const url = 'https://github.com/russmckendrick/russ-md/releases/download/v' + version + '/' + name;
    return [{
      version, url, date: published_at.slice(0,10),
      size: (image.size / 1e6).toFixed(1) + ' MB',
      checksum: Boolean(uploaded(name + '.sha256')),
      href: '/guide/releases/' + version,
    }];
  }).sort((a,b) => b.version.localeCompare(a.version, 'en', {numeric:true}));
}

// Do not let a delayed upload or a rerun of an old tag roll the site back.
export function requireLatest(releases, version) {
  if (releases[0]?.version !== version || !releases[0].checksum) {
    throw new Error('Refusing to deploy. The latest complete release must be ' + version + ' with a checksum.');
  }
}
