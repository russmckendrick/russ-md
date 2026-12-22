import { renderAsync } from 'pele/lazy';
import { examples } from './examples.js';
import { mend } from './mend.js';
import { $, copy, intake, menu, modes, note, save, say } from './window.js';

const read = $('read');
read.className = 'drawing';
let drawn, turn = 0;

// Styles in markup are refused by the site's policy, and set one by one they are not. What a
// drawing has no need of is dropped, though the renderer writes none of it.
const refused = new Set(['script', 'foreignobject', 'iframe', 'image', 'use', 'animate', 'set', 'style']);
function put({ svg, width }) {
  const parsed = new DOMParser().parseFromString(svg.replace(/ style="/g, ' data-style="'), 'image/svg+xml').documentElement;
  if (parsed.nodeName !== 'svg') throw new Error('This could not be drawn.');
  const root = document.importNode(parsed, true);
  for (const element of [root, ...root.querySelectorAll('*')]) {
    if (refused.has(element.localName.toLowerCase())) { element.remove(); continue; }
    for (const { name } of Array.from(element.attributes)) if (/^on|href$/i.test(name)) element.removeAttribute(name);
    const style = element.getAttribute('data-style');
    if (style) { element.removeAttribute('data-style'); if (!/url\s*\(/i.test(style)) element.style.cssText = style; }
  }
  // A wide drawing scrolls once its words would be too small to read.
  root.style.minWidth = `${Math.round(width * .7)}px`;
  read.replaceChildren(root);
}

function complain(error, source) {
  const block = Object.assign(document.createElement('pre'), { textContent: source });
  const reason = Object.assign(document.createElement('p'), { className: 'note', textContent: error.code === 'unsupported-diagram' ? 'The first line should say what kind of diagram this is, such as flowchart TD.' : error.message.split('\n')[0].replace(/:$/, '.') });
  if (error.line) reason.textContent = `Line ${error.line} cannot be read${error.column ? `, near character ${error.column}` : ''}.`;
  read.replaceChildren(block, reason);
}

async function draw(source) {
  const mine = ++turn;
  drawn = null;
  if (!source.trim()) return void (read.innerHTML = '<p class="note">Nothing to draw yet.</p>');
  // A diagram brought with its fence is drawn as if it had none.
  const bare = source.replace(/^\s*```(?:mermaid)?[ \t]*\n([\s\S]*?)\n?```\s*$/, '$1');
  try {
    const made = await renderAsync(bare, { fontFamily: 'Helvetica Neue, Helvetica, Arial, sans-serif', fontSize: 14, links: false, images: false });
    if (mine !== turn) return;
    put(made);
    drawn = made;
  } catch (error) {
    if (mine !== turn) return;
    complain(error, bare);
    const mended = mend(source);
    if (!mended) return;
    try { await renderAsync(mended); } catch { return; }
    if (mine !== turn) return;
    const button = Object.assign(document.createElement('button'), { type: 'button', className: 'act', textContent: 'Quote the labels' });
    button.addEventListener('click', () => doc.replace(mended, 'The labels are in quotes.'));
    read.append(Object.assign(document.createElement('p'), { className: 'note', textContent: 'Labels with brackets or colons need quotes round them. ' }), button);
  }
}

const doc = note({ key: 'diagram', sample: examples.flowchart.source, code: true, changed: draw });
const view = modes('both', 'diagram.mode');
doc.refresh();
for (const item of document.querySelectorAll('[data-example]')) {
  item.addEventListener('click', () => doc.replace(examples[item.dataset.example].source, 'Replaced your diagram.', false));
}

/* Saving */

// Other programs do not know the page's colours, so a saved drawing has them written in.
function hex(colour) {
  const probe = document.body.appendChild(document.createElement('i'));
  probe.style.color = colour;
  const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }), ink = canvas.getContext('2d');
  ink.fillStyle = getComputedStyle(probe).color;
  probe.remove();
  ink.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ink.getImageData(0, 0, 1, 1).data;
  return a === 255 ? '#' + [r, g, b].map(part => part.toString(16).padStart(2, '0')).join('') : `rgba(${r},${g},${b},${+(a / 255).toFixed(3)})`;
}
function settled(svg) {
  const theme = getComputedStyle(read), values = new Map();
  for (const [, name, value] of /^<svg[^>]* style="([^"]*)"/.exec(svg)[1].matchAll(/(--[\w-]+):((?:[^;()]|\([^)]*\))*)/g)) values.set(name, value);
  const value = (name, otherwise) => {
    const own = values.get(name) ?? theme.getPropertyValue(name).trim();
    if (!own) return otherwise === undefined ? 'currentColor' : resolve(otherwise);
    if (values.has(name)) return resolve(own);
    return CSS.supports('color', own) ? hex(own) : own.replace(/"/g, "'");
  };
  const resolve = text => {
    let out = '', i = 0;
    for (;;) {
      const at = text.indexOf('var(', i);
      if (at < 0) return out + text.slice(i);
      let depth = 1, end = at + 4;
      while (depth && end < text.length) { if (text[end] === '(') depth++; else if (text[end] === ')') depth--; end++; }
      const inner = text.slice(at + 4, end - 1), comma = inner.indexOf(',');
      out += text.slice(i, at) + value((comma < 0 ? inner : inner.slice(0, comma)).trim(), comma < 0 ? undefined : inner.slice(comma + 1).trim());
      i = end;
    }
  };
  return resolve(svg).replace(/ style="max-width:100%;height:auto;/, ` style="background:${hex('var(--bg)')};`);
}
async function picture(svg, { width, height }) {
  const image = new Image();
  image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  await image.decode();
  // Twice the size, for a sharp picture, but within what a browser will draw.
  const scale = Math.min(2, Math.sqrt(40e6 / (width * height)));
  const canvas = Object.assign(document.createElement('canvas'), { width: Math.ceil(width * scale), height: Math.ceil(height * scale) });
  const ink = canvas.getContext('2d');
  ink.fillStyle = hex('var(--bg)');
  ink.fillRect(0, 0, canvas.width, canvas.height);
  ink.drawImage(image, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise(done => canvas.toBlob(done, 'image/png'));
  if (!blob) throw new Error('the browser could not make it.');
  return blob;
}
const need = make => async () => {
  if (!drawn) return say('There is no drawing to save yet.');
  try { await make(settled(drawn.svg)); } catch (error) { say(`That could not be saved: ${error.message}`); }
};
menu('save', {
  svg: need(svg => save('diagram.svg', svg, 'image/svg+xml')),
  png: need(async svg => save('diagram.png', await picture(svg, drawn))),
  source: () => copy({ text: '```mermaid\n' + doc.text.replace(/^\s*```(?:mermaid)?[ \t]*\n([\s\S]*?)\n?```\s*$/, '$1').trimEnd() + '\n```', said: 'Copied, ready for a markdown file.' }),
});
intake({
  // From a whole document, the first diagram is the one wanted.
  take(text) { doc.replace(/```mermaid[ \t]*\r?\n([\s\S]*?)\n[ \t]*```/.exec(text)?.[1] ?? text, 'Replaced your diagram.'); },
  start() { doc.replace('', 'Cleared.'); if (!view.shows('source')) view.set('source'); $('source').focus(); },
});
