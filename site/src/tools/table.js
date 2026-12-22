// Reads a table from what people have, and writes it as what they need.
import { columns, tidy } from './convert.js';

/** Quoted fields can hold the separator, a doubled quote and a line break. */
export function separated(text, separator) {
  const rows = [[]];
  let cell = '', quoted = false, wasQuoted = false;
  const end = () => { rows.at(-1).push(wasQuoted ? cell : cell.trim()); cell = ''; wasQuoted = false; };
  for (let i = 0; i < text.length; i++) {
    const char = text[i];
    if (quoted) {
      if (char !== '"') cell += char;
      else if (text[i + 1] === '"') { cell += '"'; i++; }
      else quoted = false;
    } else if (char === '"' && !cell.trim() && !wasQuoted) { quoted = wasQuoted = true; cell = ''; }
    else if (char === separator) end();
    else if (char === '\n') { end(); rows.push([]); }
    else if (!wasQuoted || char.trim()) cell += char;
  }
  end();
  return rows.filter(row => row.some(value => value !== ''));
}

// Counts outside quotes on the first line, where every separator there is shows once a column.
function separatorOf(text) {
  const [first] = text.replace(/"(?:[^"]|"")*"/g, '').split('\n');
  const count = char => first.split(char).length - 1;
  return ['\t', ',', ';', '|'].reduce((best, char) => count(char) > count(best) ? char : best);
}

const splitRow = line => line.trim().replace(/^\|/, '').replace(/(?<!\\)\|$/, '').split(/(?<!\\)\|/)
  .map(cell => cell.trim().replace(/\\\|/g, '|').replace(/<br\s*\/?>/gi, '\n'));
const rule = /^\s*\|?\s*:?-+:?\s*(?:\|\s*:?-+:?\s*)*\|?\s*$/;

const show = value => value === null || value === undefined ? '' : typeof value === 'object' ? JSON.stringify(value) : String(value);
function fromJson(text) {
  const json = JSON.parse(text);
  if (!Array.isArray(json)) return typeof json === 'object' && json ? [['Key', 'Value'], ...Object.entries(json).map(([key, value]) => [key, show(value)])] : [[show(json)]];
  if (json.every(Array.isArray)) return json.map(row => row.map(show));
  if (!json.every(item => item && typeof item === 'object' && !Array.isArray(item))) return json.map(item => [show(item)]);
  const keys = [...new Set(json.flatMap(Object.keys))];
  return [keys, ...json.map(item => keys.map(key => show(item[key])))];
}

export function square({ rows, align = [], header = true }) {
  const width = Math.max(1, ...rows.map(row => row.length));
  const full = (rows.length ? rows : [['']]).map(row => [...row, ...Array(width - row.length).fill('')]);
  return { rows: full, align: Array.from({ length: width }, (_, i) => align[i] ?? null), header };
}

/** Takes a markdown table, wherever it is in the text, JSON, or lines with a separator. */
export function readTable(source) {
  const text = tidy(source).replace(/^\n+|\s+$/g, '');
  if (!text) throw new Error('There is nothing to read.');
  const lines = text.split('\n');
  const at = lines.findIndex((line, i) => i > 0 && line.includes('-') && rule.test(line) && lines[i - 1].includes('|')
    && splitRow(lines[i - 1]).length === splitRow(line).length);
  if (at > 0) {
    let end = at + 1;
    while (end < lines.length && lines[end].trim() && lines[end].includes('|')) end++;
    const align = splitRow(lines[at]).map(cell => /^:.*:$/.test(cell) ? 'center' : cell.endsWith(':') ? 'right' : cell.startsWith(':') ? 'left' : null);
    const rows = [lines[at - 1], ...lines.slice(at + 1, end)].map(splitRow).map(row => row.slice(0, align.length));
    const header = rows[0].some(Boolean);
    return square({ rows: header ? rows : rows.slice(1), align, header });
  }
  if (/^\s*[[{]/.test(text)) {
    try {
      return square({ rows: fromJson(text) });
    } catch (error) {
      if (!(error instanceof SyntaxError)) throw error;
    }
  }
  return square({ rows: separated(text, separatorOf(text)) });
}

const quote = (cell, separator) => /["\n\r]/.test(cell) || cell.includes(separator) || cell !== cell.trim() ? `"${cell.replace(/"/g, '""')}"` : cell;
const join = ({ rows }, separator) => rows.map(row => row.map(cell => quote(cell, separator)).join(separator)).join('\n');

function markdown({ rows, align, header }) {
  // GitHub draws no table without a header, so one that has none gets an empty one.
  const cells = (header ? rows : [align.map(() => ''), ...rows])
    .map(row => row.map(cell => cell.trim().replace(/\\?\|/g, '\\|').replace(/\s*\n\s*/g, '<br>')));
  const widths = align.map((_, i) => Math.max(3, ...cells.map(row => columns(row[i]))));
  const line = row => '| ' + row.map((cell, i) => {
    const space = widths[i] - columns(cell);
    const before = align[i] === 'right' ? space : align[i] === 'center' ? space >> 1 : 0;
    return ' '.repeat(before) + cell + ' '.repeat(space - before);
  }).join(' | ') + ' |';
  const dashes = widths.map((width, i) => {
    const left = align[i] === 'left' || align[i] === 'center' ? ':' : '', right = align[i] === 'right' || align[i] === 'center' ? ':' : '';
    return left + '-'.repeat(width - left.length - right.length) + right;
  });
  return [line(cells[0]), `| ${dashes.join(' | ')} |`, ...cells.slice(1).map(line)].join('\n');
}

function json({ rows, header }) {
  if (!header) return JSON.stringify(rows, null, 2);
  const names = new Map();
  // Two columns with one name, or none, would otherwise lose a column.
  const keys = rows[0].map((cell, i) => {
    const name = cell.trim() || `Column ${i + 1}`, count = (names.get(name) ?? 0) + 1;
    names.set(name, count);
    return count > 1 ? `${name} ${count}` : name;
  });
  return JSON.stringify(rows.slice(1).map(row => Object.fromEntries(keys.map((key, i) => [key, row[i]]))), null, 2);
}

function html({ rows, align, header }) {
  const safe = cell => cell.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/\n/g, '<br>');
  const row = (cells, tag) => '    <tr>\n' + cells.map((cell, i) =>
    `      <${tag}${align[i] ? ` style="text-align:${align[i]}"` : ''}>${safe(cell)}</${tag}>\n`).join('') + '    </tr>\n';
  const body = header ? rows.slice(1) : rows;
  return '<table>\n' + (header ? `  <thead>\n${row(rows[0], 'th')}  </thead>\n` : '')
    + (body.length ? `  <tbody>\n${body.map(cells => row(cells, 'td')).join('')}  </tbody>\n` : '') + '</table>';
}

function latex({ rows, align, header }) {
  const marks = { '\\': '\\textbackslash{}', '~': '\\textasciitilde{}', '^': '\\textasciicircum{}' };
  const safe = cell => cell.replace(/[\\~^&%$#_{}]/g, char => marks[char] ?? '\\' + char).replace(/\s*\n\s*/g, ' ');
  const lines = rows.map(row => `  ${row.map(safe).join(' & ')} \\\\`);
  if (header) lines.splice(1, 0, '  \\hline');
  const spec = align.map(side => side === 'center' ? 'c' : side === 'right' ? 'r' : 'l').join('|');
  return `\\begin{tabular}{|${spec}|}\n  \\hline\n${lines.join('\n')}\n  \\hline\n\\end{tabular}`;
}

export const formats = {
  markdown: { write: markdown, file: 'table.md' },
  csv: { write: table => join(table, ','), file: 'table.csv' },
  tsv: { write: table => join(table, '\t'), file: 'table.tsv' },
  json: { write: json, file: 'table.json' },
  html: { write: html, file: 'table.html' },
  latex: { write: latex, file: 'table.tex' },
};

/** A spreadsheet's cells have types. A date on its own has no time to show. */
export function fromSheet(rows) {
  const cell = value => value instanceof Date ? value.toISOString().replace(/T00:00:00\.000Z$/, '').replace(/\.000Z$/, 'Z') : show(value);
  const all = rows.map(row => row.map(cell)).filter(row => row.some(Boolean));
  if (!all.length) throw new Error('The first sheet is empty.');
  const width = Math.max(...all.map(row => row.findLastIndex(Boolean) + 1));
  return square({ rows: all.map(row => row.slice(0, width)) });
}
