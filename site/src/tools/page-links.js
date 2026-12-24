import { page } from './convert.js';
import { inspect } from './inspect.js';
import { linked } from './samples.js';
import { $, copy, intake, modes, note, openLinksBeside } from './window.js';

const make = (tag, text) => Object.assign(document.createElement(tag), { textContent: text });
const show = line => { if (!view.shows('source')) view.set('source'); doc.line(line); };

const doc = note({ key: 'note', sample: linked, changed(text) {
  const { findings, headings, links } = inspect(text);
  $('read').innerHTML = page(text).preview;
  openLinksBeside($('read'));
  $('count').textContent = findings.length ? `${findings.length} ${findings.length === 1 ? 'issue' : 'issues'}` : 'No issues found';
  $('findings').replaceChildren(...findings.map(({ kind, text: what, line, why }) => {
    const item = make('button', '');
    item.type = 'button';
    item.className = 'item';
    item.append(make('strong', kind), make('span', what), make('span', why), make('small', `Line ${line}`));
    item.addEventListener('click', () => show(line));
    return item;
  }));
  if (!findings.length) $('findings').append(Object.assign(make('p', links ? `${links} ${links === 1 ? 'link or image was' : 'links and images were'} checked. Addresses on the web are not visited.` : 'There are no links here.'), { className: 'quiet' }));
  $('anchors').replaceChildren(...headings.map(({ text: title, anchor, depth }) => {
    const item = make('button', title || '(no words)');
    item.type = 'button';
    item.dataset.depth = Math.min(depth, 4);
    item.title = `Copy #${anchor}`;
    item.append(make('small', '#' + anchor));
    item.addEventListener('click', () => copy({ text: '#' + anchor, said: `Copied #${anchor}` }));
    return item;
  }));
  if (!headings.length) $('anchors').textContent = 'No headings.';
} });
const view = modes('source', 'links.mode');
doc.refresh();
$('read').addEventListener('click', event => { if (event.target.closest('a')?.getAttribute('href')?.startsWith('#')) event.preventDefault(); });
intake({
  take: text => doc.replace(text, 'Replaced what was here.'),
  start() { doc.replace('', 'Cleared.'); view.set('source'); $('source').focus(); },
});
