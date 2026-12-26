// What the tools share: take text in, keep it for this tab, switch views and copy out.
import { tidy } from './convert.js';

export const $ = id => document.getElementById(id);
const sheet = $('sheet');

export const kept = {
  get(key) { try { return sessionStorage.getItem('tools.' + key); } catch { return null; } },
  set(key, value) { try { sessionStorage.setItem('tools.' + key, value); } catch { /* it is only for coming back */ } },
  drop(key) { try { sessionStorage.removeItem('tools.' + key); } catch { /* as above */ } },
};

// Keep all links available without JavaScript. On small screens the list folds away.
const navigation = document.querySelector('.tool-index details');
if (navigation) setupNavigation(navigation);

function setupNavigation(navigation) {
  const compact = matchMedia('(max-width:1000px)');
  const toggle = navigation.querySelector('summary');
  let collapsed = kept.get('sidebar') === 'collapsed';
  function labelNavigation() {
    const label = compact.matches ? 'Switch tools' : navigation.open ? 'Hide tools sidebar' : 'Show tools sidebar';
    toggle.title = label;
    toggle.setAttribute('aria-label', label);
  }
  function fitNavigation() {
    navigation.open = !compact.matches && !collapsed;
    labelNavigation();
  }
  navigation.addEventListener('toggle', () => {
    if (!compact.matches) {
      collapsed = !navigation.open;
      kept.set('sidebar', collapsed ? 'collapsed' : 'expanded');
    }
    labelNavigation();
  });
  fitNavigation();
  compact.addEventListener('change', fitNavigation);
  document.addEventListener('click', event => {
    if (compact.matches && !navigation.contains(event.target)) navigation.open = false;
  });
  navigation.addEventListener('keydown', event => {
    if (event.key !== 'Escape' || !compact.matches) return;
    navigation.open = false;
    toggle.focus();
  });
}

/* The line at the foot of the sheet */

let hide;
export function say(message, undo) {
  const toast = $('toast');
  toast.replaceChildren(message);
  if (undo) {
    const button = document.createElement('button');
    button.type = 'button';
    button.textContent = 'Undo';
    button.onclick = () => { toast.classList.remove('on'); undo(); };
    toast.append(button);
  }
  toast.classList.add('on');
  clearTimeout(hide);
  hide = setTimeout(() => toast.classList.remove('on'), undo ? 8000 : 4000);
}

/* Copying and saving */

// The copy command takes the HTML as it is. The newer clipboard reads it as part of this page
// first, where the security policy objects to the table's borders, so it is only the fallback.
function copyCommand({ html, text }) {
  let filled = false;
  const fill = event => {
    event.preventDefault();
    event.stopImmediatePropagation();
    if (html) event.clipboardData.setData('text/html', html);
    event.clipboardData.setData('text/plain', text);
    filled = true;
  };
  document.addEventListener('copy', fill, true);
  // Safari allows the command only while something is selected.
  const selection = getSelection();
  selection.selectAllChildren(document.querySelector('h1'));
  try {
    return document.execCommand('copy') && filled;
  } catch {
    return false;
  } finally {
    document.removeEventListener('copy', fill, true);
    selection.removeAllRanges();
  }
}
export async function copy(value, button) {
  let done = copyCommand(value);
  if (!done) {
    try {
      const types = { 'text/plain': new Blob([value.text], { type: 'text/plain' }) };
      if (value.html) types['text/html'] = new Blob([value.html], { type: 'text/html' });
      await navigator.clipboard.write([new ClipboardItem(types)]);
      done = true;
    } catch { /* said below */ }
  }
  if (!done) return say('The browser did not allow the copy. Select the text and copy it.');
  say(value.said ?? 'Copied');
  if (!button) return;
  const label = button.dataset.label ??= button.textContent;
  button.textContent = 'Copied';
  clearTimeout(button.reset);
  button.reset = setTimeout(() => { button.textContent = label; }, 2000);
}
export function save(name, data, type = 'text/plain') {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(data instanceof Blob ? data : new Blob([data], { type: type + ';charset=utf-8' }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
  say(`Saved ${name}`);
}
/** A file name from the first heading, or the one given. */
export function fileName(title, extension, otherwise = 'note') {
  const name = (title ?? '').normalize('NFC').replace(/[\\/:*?"<>|\u0000-\u001f]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 80).replace(/^\.+/, '');
  return `${name || otherwise}.${extension}`;
}

/* Views */

export function modes(first, key) {
  const buttons = Array.from($('modes').querySelectorAll('button'));
  const panes = sheet.querySelector('.panes');
  const both = buttons.find(button => button.dataset.mode === 'both');
  let wanted = kept.get(key) ?? first;
  if (!buttons.some(button => button.dataset.mode === wanted)) wanted = first;
  const show = () => {
    const narrow = panes.clientWidth < 720;
    if (both) both.hidden = narrow;
    sheet.dataset.mode = wanted === 'both' && (narrow || !both) ? 'read' : wanted;
    for (const button of buttons) button.setAttribute('aria-pressed', button.dataset.mode === sheet.dataset.mode);
  };
  const set = mode => { wanted = mode; kept.set(key, mode); show(); };
  for (const button of buttons) button.addEventListener('click', () => set(button.dataset.mode));
  new ResizeObserver(show).observe(panes);
  show();
  return { set, get: () => sheet.dataset.mode, shows: mode => sheet.dataset.mode === mode || sheet.dataset.mode === 'both' };
}

/** Remember the output format for this tab. */
export function choices(key, changed) {
  const select = $('format');
  const mark = choice => {
    select.value = choice;
    kept.set(key, choice);
  };
  const set = choice => { mark(choice); changed(choice); };
  select.addEventListener('change', () => set(select.value));
  const saved = kept.get(key);
  return { set, mark, first: Array.from(select.options).some(option => option.value === saved) ? saved : select.value };
}

/* Taking text in */

const typing = target => target instanceof Element && target.closest('input, textarea, [contenteditable]');
const mac = /Mac|iPhone|iPad/.test(navigator.platform);

/** `take` is given text, or a file with `readFile`. `start` empties the tool. */
export function intake({ take, readFile, start }) {
  $('paste-key').textContent = mac ? '⌘V' : 'Ctrl V';
  $('paste-key').hidden = !matchMedia('(hover: hover)').matches;
  const file = async item => {
    if (item.size > 10 * 1024 * 1024) return say('That file is over 10 MB.');
    try {
      if (!await readFile?.(item)) take(await item.text(), item.name);
    } catch (error) {
      say(`${item.name} could not be read. ${error.message}`);
    }
  };
  document.addEventListener('paste', event => {
    if (typing(event.target)) return;
    const [item] = event.clipboardData.files;
    const text = event.clipboardData.getData('text/plain');
    if (!text && !item) return;
    event.preventDefault();
    if (text) take(text); else file(item);
  });
  $('paste').addEventListener('click', async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text) take(text); else say('There is no text on the clipboard.');
    } catch {
      document.activeElement?.blur();
      say(mac ? 'Press ⌘V to paste.' : 'Press Ctrl V to paste.');
    }
  });
  $('new')?.addEventListener('click', start);
  $('open')?.addEventListener('click', () => $('file').click());
  $('file')?.addEventListener('change', event => {
    const [item] = event.target.files;
    event.target.value = '';
    if (item) file(item);
  });
  if (!$('file')) return;
  let inside = 0;
  const drag = on => sheet.classList.toggle('drop', on);
  addEventListener('dragenter', event => { if (event.dataTransfer.types.includes('Files')) { inside++; drag(true); } });
  addEventListener('dragleave', () => { inside = Math.max(0, inside - 1); if (!inside) drag(false); });
  addEventListener('dragover', event => { if (event.dataTransfer.types.includes('Files')) event.preventDefault(); });
  addEventListener('drop', event => {
    inside = 0;
    drag(false);
    const [item] = event.dataTransfer.files;
    if (!item) return;
    event.preventDefault();
    file(item);
  });
}

/* The source, painted as the app paints it */

const safe = text => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const mark = text => `<i>${safe(text)}</i>`;
const inline = text => {
  let out = '', last = 0;
  for (const match of text.matchAll(/(`+)(?!`)(.+?)(?<!`)\1(?!`)|(\*\*|__)(?=\S)(.+?)(?<=\S)\3|(~~)(?=\S)(.+?)(?<=\S)~~|(!?\[)([^\]\n]*)(\]\([^)\n]*\))/g)) {
    out += safe(text.slice(last, match.index));
    if (match[1]) out += mark(match[1]) + `<code>${safe(match[2])}</code>` + mark(match[1]);
    else if (match[3]) out += mark(match[3]) + `<b>${safe(match[4])}</b>` + mark(match[3]);
    else if (match[5]) out += mark('~~') + `<s>${safe(match[6])}</s>` + mark('~~');
    else out += mark(match[7]) + `<u>${safe(match[8])}</u>` + mark(match[9]);
    last = match.index + match[0].length;
  }
  return out + safe(text.slice(last));
};
function paintMarkdown(lines) {
  let fence = '', matter = lines[0]?.trim() === '---' && lines.indexOf('---', 1) > 0;
  return lines.map((line, i) => {
    if (matter) {
      if (i && line.trim() === '---') matter = false;
      return mark(line);
    }
    const [, run] = /^\s*(?:>\s*)*(`{3,}|~{3,})/.exec(line) ?? [];
    if (run && (!fence || (run[0] === fence[0] && run.length >= fence.length && !/[^`~\s>]/.test(line)))) {
      fence = fence ? '' : run;
      return mark(line);
    }
    if (fence) return `<code>${safe(line)}</code>`;
    let match = /^(\s{0,3}#{1,6}\s)(.*)$/.exec(line);
    if (match) return mark(match[1]) + `<b>${inline(match[2])}</b>`;
    match = /^(\s*(?:>\s?)*)([-*+]|\d+[.)])(\s+\[[xX]\]\s)(.*)$/.exec(line);
    if (match) return mark(match[1] + match[2] + match[3]) + `<s>${safe(match[4])}</s>`;
    match = /^(\s*(?:>\s?)*)((?:[-*+]|\d+[.)])(?:\s+\[ \])?\s)?(.*)$/.exec(line);
    if (/^\s*\|?[\s:|-]+$/.test(line)) return mark(line);
    return mark(match[1] + (match[2] ?? '')) + inline(match[3]);
  });
}
function paintCode(lines) {
  return lines.map(line => /^\s*%%/.test(line) ? mark(line)
    : safe(line).replace(/&quot;|"[^"]*"|\||(?:--?|==?|-\.)+(?:&gt;)+|&lt;?--+|---+/g, found => found.startsWith('"') ? `<em>${found}</em>` : `<i>${found}</i>`)
      .replace(/^(\s*)([a-zA-Z][\w-]*)(?=\s|$)/, (whole, space, word) => /^(flowchart|graph|sequenceDiagram|stateDiagram|classDiagram|erDiagram|gantt|pie|mindmap|timeline|gitGraph|journey|quadrantChart|kanban|subgraph|end|participant|actor|note|Note|loop|alt|else|opt|par|section|title|direction|state|class|commit|branch|checkout|merge|dateFormat)(-v2)?$/.test(word) ? `${space}<b>${word}</b>` : whole));
}

/**
 * The document in the source field. `changed` runs when it changes. Until something is typed or
 * pasted it holds the sample, which gives way to whatever arrives.
 */
export function note({ key, sample, code = false, changed }) {
  const field = $('source'), paint = $('paint');
  const saved = kept.get(key);
  let own = saved !== null;
  let text = own ? saved : sample;
  let painted = [];

  const draw = () => {
    const lines = (code ? paintCode : paintMarkdown)(text.split('\n'));
    lines.forEach((html, i) => {
      if (painted[i] === html) return;
      const line = paint.children[i] ?? paint.appendChild(document.createElement('div'));
      line.innerHTML = html;
    });
    while (paint.children.length > lines.length) paint.lastChild.remove();
    painted = lines;
  };
  const update = () => { draw(); changed(text, own); };
  const put = (value, mine) => {
    text = tidy(value);
    own = mine;
    field.value = text;
    if (own) kept.set(key, text); else kept.drop(key);
    update();
  };
  field.value = text;
  field.addEventListener('input', () => {
    text = field.value;
    own = true;
    kept.set(key, text);
    update();
  });
  // The sample is picked up whole, so that typing or pasting over it replaces it.
  field.addEventListener('focus', () => { if (!own) requestAnimationFrame(() => field.select()); });

  let unlit;
  return {
    get text() { return text; },
    get own() { return own; },
    refresh: update,
    /** The same document, changed by the tool. */
    write(value) { put(value, true); },
    replace(value, message, mine = true) {
      const before = [text, own];
      put(value, mine);
      $('source-pane').scrollTop = $('read-pane').scrollTop = 0;
      if (before[1] && before[0].trim() && before[0] !== text) say(message, () => put(...before));
    },
    /** Brings a line into view and marks it for a moment. */
    line(number) {
      const line = paint.children[number - 1];
      if (!line) return;
      const pane = $('source-pane');
      pane.scrollTop += line.getBoundingClientRect().top - pane.getBoundingClientRect().top - pane.clientHeight / 3;
      for (const lit of paint.querySelectorAll('.lit')) lit.classList.remove('lit');
      line.classList.add('lit');
      clearTimeout(unlit);
      unlit = setTimeout(() => line.classList.remove('lit'), 2600);
    },
  };
}

/** A link in what is shown opens beside the tool, so that following it loses nothing. */
export function openLinksBeside(element) {
  for (const link of element.querySelectorAll('a[href]')) if (!link.getAttribute('href').startsWith('#')) Object.assign(link, { target: '_blank', rel: 'noopener noreferrer' });
}
export function menu(id, actions) {
  const box = $(id);
  for (const button of box.querySelectorAll('[data-do]')) button.addEventListener('click', () => { box.open = false; actions[button.dataset.do](button); });
  document.addEventListener('click', event => { if (!box.contains(event.target)) box.open = false; });
  box.addEventListener('keydown', event => { if (event.key === 'Escape') { box.open = false; box.querySelector('summary').focus(); } });
}
