// Front matter: the details some apps and site builders read from the top of a markdown file.
import { dump, load } from 'js-yaml';
import { TomlDate, parse, stringify } from 'smol-toml';
import { tidy } from './convert.js';

const day = /^\d{4}-\d\d-\d\d$/;
const plain = value => value instanceof Date
  ? value.toISOString().replace(/T00:00:00(\.000)?Z?$/, '')
  : Array.isArray(value) ? value.map(plain)
    : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).map(([key, inner]) => [key, plain(inner)])) : value;

export function write(data, format) {
  // Nothing is written for a detail that was left empty.
  const kept = Object.fromEntries(Object.entries(data).filter(([, value]) => value !== '' && value !== undefined && value !== null && !(Array.isArray(value) && !value.length)));
  if (format === 'json') return JSON.stringify(kept, null, 2);
  if (format === 'toml') {
    if (day.test(kept.date)) kept.date = new TomlDate(kept.date);
    return `+++\n${stringify(kept).trim()}\n+++`;
  }
  if (!Object.keys(kept).length) return '---\n---';
  // The writer quotes a date to keep it as text. Most readers of front matter want it as a date.
  return `---\n${dump(kept, { lineWidth: -1 }).replace(/^(date: )(['"])(\d{4}-\d\d-\d\d)\2$/m, '$1$3')}---`;
}

/** Takes front matter alone or at the top of a whole file. Throws with a message to show. */
export function readMatter(source) {
  const text = tidy(source).trim();
  let format, inner;
  const toml = /^\+\+\+[ \t]*\n([\s\S]*?)(?:^|\n)\+\+\+[ \t]*(?:\n|$)/.exec(text), yaml = /^---[ \t]*\n([\s\S]*?)(?:^|\n)(?:---|\.\.\.)[ \t]*(?:\n|$)/.exec(text);
  if (toml) [format, inner] = ['toml', toml[1]];
  else if (yaml) [format, inner] = ['yaml', yaml[1]];
  else if (text.startsWith('{')) [format, inner] = ['json', text];
  else if (/^(---|\+\+\+)/.test(text)) throw new Error('The closing line is missing.');
  else throw new Error('Front matter starts with ---, +++ or {.');
  const data = format === 'json' ? JSON.parse(inner) : format === 'toml' ? parse(inner) : inner.trim() ? load(inner) : {};
  if (!data || typeof data !== 'object' || Array.isArray(data)) throw new Error('This is not a list of names and values.');
  return { format, data: plain(data) };
}

/** What a reader of the file may trip over, or nothing. */
export function complaint(data) {
  if (typeof data.title !== 'string' || !data.title.trim()) return 'Most things that read front matter want a title.';
  if (data.tags !== undefined && !Array.isArray(data.tags)) return 'Tags should be a list.';
  if (data.date !== undefined && Number.isNaN(Date.parse(data.date))) return 'The date is not one that can be read.';
  return '';
}
