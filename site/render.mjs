// Give Astro the same HTML, syntax colours and diagrams as File → Export as Web Page.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { published } from './releases.mjs';

const releases = published(JSON.parse(readFileSync('target/releases.json', 'utf8')));
if (!releases.length) throw new Error('No published Mac disk images found');
const read = file => readFileSync('docs/guide/' + file, 'utf8');
const save = (file, text) => writeFileSync('target/site-build/' + file, text);
const index = read('README.md');
const files = ['README.md', ...Array.from(index.matchAll(/^\| \[.*?\]\(([\w-]+\.md)\)/gm), m => m[1])];
const route = file => file === 'README.md' ? '/guide' : '/guide/' + file.slice(0, -3);
const screenshots = [];
const notes = {};
for (const file of files) {
  // Standalone exports intentionally disable local note links and escape raw HTML.
  // Keep only the guide's known screenshot markup, and resolve chapters as web links.
  notes[file] = read(file)
    .replace(/<p align="center">\s*<picture>\s*<source .*?srcset="\.\.\/images\/([\w-]+\.png)">\s*<img src="\.\.\/images\/([\w-]+\.png)" alt="([^"]+)">\s*<\/picture>\s*<\/p>/g,
      (_, dark, light, alt) => 'GUIDESHOT' + (screenshots.push({ light, dark, alt }) - 1))
    .replace(/\]\(([\w-]+\.md)(#[^)]+)?\)/g, (original, name, anchor) =>
      files.includes(name) ? '](https://russ.md' + route(name) + (anchor || '') + ')' : original);
}
for (const release of releases) {
  const file = release.version + '.md';
  notes[file] = readFileSync('docs/releases/' + file, 'utf8');
  files.push(file);
}
save('src/latest.json', JSON.stringify(releases[0]));
save('public/_redirects', '/releases ' + releases[0].href + ' 302\n/releases/* /guide/releases/:splat 302\n');
const { light, dark } = JSON.parse(execFileSync('target/debug/examples/guide', {
  input: JSON.stringify(notes), maxBuffer: 16 * 1024 * 1024,
}));
const styles = html => html.split('<style>')[1].split('</style>')[0];
const css = styles(light[files[0]]);
const night = styles(dark[files[0]]).split('}')[0] + '}';
save('public/paper.css', css + '\n' + night.replace(':root', ':root[data-theme=dark]') +
  '\n@media (prefers-color-scheme: dark) { ' + night.replace(':root', ':root:not([data-theme=light])') + ' }');

function illustration({light, dark, alt}) {
  return ['light', 'dark'].map(mode => {
    const src = '/images/' + (mode === 'light' ? light : dark);
    return `<a class="zoom ${mode}" href="${src}"><img src="${src}" alt="${alt}" loading="lazy"></a>`;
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
  return { href, title: title.text, sections, body, release };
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
