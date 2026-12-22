import { page } from './convert.js';
import { inspect } from './inspect.js';
import { answer } from './samples.js';
import { $, copy, fileName, intake, menu, modes, note, openLinksBeside, save } from './window.js';

const read = $('read');
let html, title;

const row = ({ text, depth, line, anchor }) => {
  const button = document.createElement('button');
  button.type = 'button';
  button.dataset.depth = Math.min(depth, 4);
  button.textContent = text || '(no words)';
  button.addEventListener('click', () => {
    if (view.shows('read')) go(anchor);
    if (view.shows('source')) doc.line(line);
  });
  return button;
};
const go = anchor => {
  const pane = $('read-pane');
  const heading = Array.from(read.querySelectorAll('[data-anchor]')).find(item => item.dataset.anchor === anchor);
  if (heading) pane.scrollTop += heading.getBoundingClientRect().top - pane.getBoundingClientRect().top - 24;
};
read.addEventListener('click', event => {
  const href = event.target.closest('a')?.getAttribute('href');
  if (!href?.startsWith('#')) return;
  event.preventDefault();
  try { go(decodeURIComponent(href.slice(1))); } catch { go(href.slice(1)); }
});

const fact = (name, value) => {
  const box = document.createElement('div');
  box.append(Object.assign(document.createElement('dt'), { textContent: name }), Object.assign(document.createElement('dd'), { textContent: value }));
  return box;
};
const doc = note({ key: 'note', sample: answer, changed(text) {
  const made = page(text), found = inspect(text);
  html = made.html;
  title = found.headings[0]?.text;
  read.innerHTML = made.preview || '<p class="nothing">Nothing here yet. Paste some markdown.</p>';
  openLinksBeside(read);
  $('contents').replaceChildren(...found.headings.map(row));
  if (!found.headings.length) $('contents').textContent = 'No headings.';
  $('facts').replaceChildren(fact('Words', found.words.toLocaleString('en-GB')), fact('To read', found.words < 225 ? 'Under 1 min' : Math.round(found.words / 225) + ' min'),
    fact('Headings', found.headings.length), fact('Links', found.links));
} });
const view = modes('read', 'preview.mode');
doc.refresh();

const style = `:root{color-scheme:light dark}body{max-width:640px;margin:48px auto;padding:0 24px;font:16px/1.72 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;color:light-dark(#26221e,#ebe5dd);background:light-dark(#fcfbf8,#211f1d)}h1,h2,h3{font-family:ui-serif,"New York",Georgia,serif;line-height:1.25}a{color:light-dark(#2f5aa8,#8fb0f0)}pre{padding:14px 16px;border-radius:10px;overflow:auto;background:light-dark(#f4f0e8,#1c1a18)}code{font:.85em/1.65 ui-monospace,Menlo,Consolas,monospace}table{border-collapse:collapse}th,td{border:1px solid light-dark(#dcd8d1,#443f3a);padding:5px 10px}blockquote{margin-left:0;padding-left:16px;border-left:3px solid light-dark(#dcd8d1,#443f3a)}img{max-width:100%}.task{list-style:none;margin-left:-1.4em}`;
const safe = text => text.replace(/&/g, '&amp;').replace(/</g, '&lt;');
menu('save', {
  page: () => save(fileName(title, 'html'), `<!doctype html>\n<html lang="en">\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width">\n<title>${safe(title ?? 'Note')}</title>\n<style>${style}</style>\n<body>\n${html}\n</body>\n</html>\n`, 'text/html'),
  markdown: () => save(fileName(title, 'md'), doc.text, 'text/markdown'),
  html: () => copy({ text: html, said: 'Copied the HTML.' }),
});
intake({
  take(text) { doc.replace(text, 'Replaced what was here.'); if (!view.shows('read')) view.set('read'); },
  start() { doc.replace('', 'Cleared.'); view.set('source'); $('source').focus(); },
});
