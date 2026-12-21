// Only this part of the build needs macOS. Render the tagged sources before
// signing, then let Astro select published versions once the release is live.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';

const read = file => readFileSync('docs/guide/' + file, 'utf8');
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
for (const file of readdirSync('docs/releases')) {
  if (/^\d+\.\d+\.\d+\.md$/.test(file)) {
    notes[file] = readFileSync('docs/releases/' + file, 'utf8');
  }
}
const { light, dark } = JSON.parse(execFileSync(process.argv[2], {
  input: JSON.stringify(notes), maxBuffer: 16 * 1024 * 1024,
}));
writeFileSync('target/site-inputs/notes.json', JSON.stringify({files, screenshots, light, dark}));
