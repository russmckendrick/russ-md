import { readFileSync, writeFileSync } from 'node:fs';
import { published, requireLatest } from './releases.mjs';

const releases = published(JSON.parse(readFileSync('target/releases.json', 'utf8')));
if (!releases.length) throw new Error('No published Mac disk images found');
const expected = process.argv[2];
if (expected) requireLatest(releases, expected);
const {files, screenshots, light, dark} = JSON.parse(readFileSync('target/site-inputs/notes.json', 'utf8'));
const save = (file, text) => writeFileSync('target/site-build/' + file, text);
const route = file => file === 'README.md' ? '/guide' : '/guide/' + file.slice(0, -3);
for (const release of releases) {
  const file = release.version + '.md';
  if (!light[file] || !dark[file]) throw new Error('Missing rendered release notes for ' + file);
  files.push(file);
}
save('src/latest.json', JSON.stringify(releases[0]));
save('public/_redirects', '/releases ' + releases[0].href + ' 302\n/releases/* /guide/releases/:splat 302\n');
const styles = html => html.split('<style>')[1].split('</style>')[0];
const css = styles(light[files[0]]);
const night = styles(dark[files[0]]).split('}')[0] + '}';
save('public/paper.css', css + '\n' + night.replace(':root', ':root[data-theme=dark]') +
  '\n@media (prefers-color-scheme: dark) { ' + night.replace(':root', ':root:not([data-theme=light])') + ' }');

function illustration({light, dark, alt}) {
  return ['light', 'dark'].map(mode => {
    const src = '/images/' + (mode === 'light' ? light : dark);
    // Screenshots are 1600 by 1093. Keep their place while they load, so a link to a section
    // further down the page stays on it.
    const size = src.endsWith('.png') ? ' width="439" height="300"' : '';
    return `<a class="zoom ${mode}" href="${src}"><img src="${src}"${size} alt="${alt}" loading="lazy"></a>`;
  }).join('');
}

const diagram = /<figure class="diagram">([\s\S]*?)<\/figure>/g;
const pages = files.map(file => {
  const release = releases.find(item => item.version + '.md' === file);
  const href = release?.href ?? route(file);
  const diagrams = Array.from(dark[file].matchAll(diagram), m => m[1]);
  let count = 0;
  const body = light[file].split('<main>')[1].split('</main>')[0]
    .replaceAll('href="https://russ.md/guide', 'href="/guide')
    .replace(/<p>GUIDESHOT(\d+)<\/p>/g, (_, i) => illustration(screenshots[i]))
    .replace(diagram, (_, svg) => {
      const name = file.slice(0,-3) + '-' + ++count;
      const light = name + '-light.svg', dark = name + '-dark.svg';
      save('public/images/' + light, svg);
      save('public/images/' + dark, diagrams[count - 1]);
      const alt = svg.replace(/<style[\s\S]*?<\/style>/g, '').replace(/<[^>]*>/g, ' ').trim().replace(/\s+/g, ' ');
      return '<figure class="diagram">' + illustration({light, dark, alt}) + '</figure>';
    });
  const headings = Array.from(body.matchAll(/<h([1-3]) id="([^"]+)">(.*?)<\/h\1>/g),
    ([, level, id, text]) => ({ level, id, text }));
  const [title, ...sections] = headings;
  // The opening paragraph, or as many of its sentences as fit where a link is shown.
  const opening = plain(body.match(/<p>([\s\S]*?)<\/p>/)?.[1] ?? '');
  const about = opening.length > 200 ? opening.slice(0, 200).match(/^.*[.!?](?= )/)?.[0]
    ?? opening.slice(0, 199).replace(/\s+\S*$/, '') + '…' : opening;
  return { href, title: title.text, about, sections, body, release };
});
save('src/guide.json', JSON.stringify(pages));

// Index sections, so a result opens at the relevant paragraph in a long chapter.
function plain(html) {
  return html.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim()
    .replaceAll('&#39;', "'").replaceAll('&quot;', '"')
    .replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&');
}
const search = pages.flatMap(({href, title, body}) =>
  body.trim().split(/(?=<h[1-3] )/).map(section => {
    const [, id, heading] = section.match(/^<h[1-3] id="([^"]+)">(.*?)<\/h/) || [];
    if (!id) return null;
    return {
      href: href + '#' + id, title: plain(title), heading: plain(heading),
      text: plain(section),
    };
  }).filter(Boolean)
);
save('public/search.json', JSON.stringify(search));
