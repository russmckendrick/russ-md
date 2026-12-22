import { formats, fromSheet, readTable, square } from './table.js';
import { $, choices, copy, intake, kept, modes, save, say } from './window.js';

const sample = { rows: [['Walk', 'Miles', 'Best in'], ['Coast path', '7.5', 'May'], ['Old railway', '4', 'Any month'], ['The long ridge', '11', 'September']], align: [null, 'right', null], header: true };
const grid = $('grid'), output = $('output');
let table = sample, at = [0, 0], format = 'markdown', past = [], future = [];
try { table = JSON.parse(kept.get('table')) ?? sample; } catch { /* the sample will do */ }

const clone = value => structuredClone(value);
const cellAt = ([row, column]) => grid.querySelector(`[data-at="${row},${column}"]`);

function wrote() {
  kept.set('table', JSON.stringify(table));
  output.textContent = formats[format].write(table);
  for (const button of document.querySelectorAll('[data-align]')) button.setAttribute('aria-pressed', (table.align[at[1]] ?? 'left') === button.dataset.align);
  const act = name => $('bar').querySelector(`[data-do=${name}]`);
  act('header').setAttribute('aria-pressed', table.header);
  act('undo').disabled = !past.length;
  act('redo').disabled = !future.length;
  act('dropRow').disabled = table.rows.length < 2;
  act('dropColumn').disabled = table.align.length < 2;
}
function mark() {
  for (const cell of grid.querySelectorAll('.here')) cell.classList.remove('here');
  cellAt(at)?.classList.add('here');
}
function draw(focus) {
  const box = document.createElement('table');
  table.rows.forEach((row, r) => {
    const line = box.insertRow();
    row.forEach((value, c) => {
      const cell = line.appendChild(document.createElement(table.header && !r ? 'th' : 'td'));
      cell.dataset.at = `${r},${c}`;
      cell.textContent = value;
      cell.className = table.align[c] ?? '';
      cell.contentEditable = 'plaintext-only';
      if (cell.contentEditable !== 'plaintext-only') cell.contentEditable = 'true';
      cell.setAttribute('role', 'textbox');
      cell.setAttribute('aria-label', `${table.header && !r ? 'Heading' : `Row ${r + (table.header ? 0 : 1)}`}, column ${c + 1}`);
    });
  });
  at = [Math.min(at[0], table.rows.length - 1), Math.min(at[1], table.align.length - 1)];
  grid.replaceChildren(box);
  mark();
  wrote();
  if (focus) go(at);
}
function go(place) {
  const cell = cellAt(place);
  if (!cell) return;
  cell.focus();
  getSelection().selectAllChildren(cell);
  getSelection().collapseToEnd();
}
const remember = () => { past.push(clone(table)); if (past.length > 100) past.shift(); future = []; };
function change(edit, focus = true) { remember(); edit(table); draw(focus); }

let typing = null;
grid.addEventListener('focusin', event => {
  const cell = event.target.closest('[data-at]');
  if (!cell) return;
  at = cell.dataset.at.split(',').map(Number);
  typing = null;
  mark();
  wrote();
});
grid.addEventListener('input', event => {
  const cell = event.target.closest('[data-at]');
  // One step of undo for each visit to a cell.
  if (typing !== cell) { remember(); typing = cell; }
  const [row, column] = cell.dataset.at.split(',');
  table.rows[row][column] = cell.innerText.replace(/\n$/, '').replace(/\u00a0/g, ' ');
  wrote();
});
grid.addEventListener('keydown', event => {
  if (event.isComposing) return;
  const [row, column] = at;
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'z') { event.preventDefault(); actions[event.shiftKey ? 'redo' : 'undo'](); }
  else if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault();
    if (row + 1 < table.rows.length) go([row + 1, column]); else { at = [row + 1, column]; change(value => value.rows.push(value.align.map(() => ''))); }
  } else if (event.key === 'Tab' && !event.shiftKey && row === table.rows.length - 1 && column === table.align.length - 1 && table.rows[row].some(Boolean)) {
    event.preventDefault();
    at = [row + 1, 0];
    change(value => value.rows.push(value.align.map(() => '')));
  } else if (event.key === 'ArrowUp' && row) { event.preventDefault(); go([row - 1, column]); }
  else if (event.key === 'ArrowDown' && row + 1 < table.rows.length) { event.preventDefault(); go([row + 1, column]); }
});
// Cells from a spreadsheet fill the grid from the cell they are pasted into.
grid.addEventListener('paste', event => {
  event.preventDefault();
  const text = event.clipboardData.getData('text/plain').replace(/\r\n?/g, '\n').replace(/\n$/, '');
  if (!text.includes('\t')) return void document.execCommand('insertText', false, text.replace(/\n/g, ' '));
  const { rows } = readTable(text), [row, column] = at;
  change(value => {
    rows.forEach((cells, r) => cells.forEach((cell, c) => { (value.rows[row + r] ??= [])[column + c] = cell; }));
    value.rows = value.rows.map(cells => Array.from(cells, cell => cell ?? ''));
    Object.assign(value, square(value));
  });
});

const actions = {
  addRow: () => { at = [at[0] + 1, at[1]]; change(value => value.rows.splice(at[0], 0, value.align.map(() => ''))); },
  addColumn: () => { at = [at[0], at[1] + 1]; change(value => { value.rows.forEach(row => row.splice(at[1], 0, '')); value.align.splice(at[1], 0, null); }); },
  dropRow: () => change(value => value.rows.splice(at[0], 1)),
  dropColumn: () => change(value => { value.rows.forEach(row => row.splice(at[1], 1)); value.align.splice(at[1], 1); }),
  header: () => change(value => { value.header = !value.header; }, false),
  undo: () => { if (past.length) { future.push(clone(table)); table = past.pop(); typing = null; draw(grid.contains(document.activeElement)); } },
  redo: () => { if (future.length) { past.push(clone(table)); table = future.pop(); typing = null; draw(grid.contains(document.activeElement)); } },
};
$('bar').addEventListener('click', event => {
  const button = event.target.closest('button');
  if (button?.dataset.align) change(value => { value.align[at[1]] = button.dataset.align === 'left' ? null : button.dataset.align; });
  else if (button) actions[button.dataset.do]();
});

const view = modes('read', 'table.mode');
let started = false;
const list = choices('table.format', choice => { format = choice; wrote(); if (started) view.set('source'); });
draw();
list.set(list.first);
started = true;
const load = made => { change(() => { table = made; at = [0, 0]; }, false); view.set('read'); say(`${made.rows.length} rows, ${made.align.length} columns`, actions.undo); };
$('copy').addEventListener('click', event => copy({ text: formats[format].write(table) }, event.currentTarget));
$('save').addEventListener('click', () => save(formats[format].file, formats[format].write(table)));
intake({
  take(text) { try { load(readTable(text)); } catch (error) { say(error.message); } },
  async readFile(file) {
    if (/\.xls$/i.test(file.name)) throw new Error('Save it as .xlsx or CSV first.');
    if (!/\.xlsx$/i.test(file.name)) return false;
    const { readSheet } = await import('read-excel-file/universal');
    load(fromSheet(await readSheet(await file.arrayBuffer())));
    return true;
  },
  start() { load({ rows: [['', '', ''], ['', '', ''], ['', '', '']], align: [null, null, null], header: true }); go([0, 0]); },
});
