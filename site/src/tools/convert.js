/*! Includes marked, https://github.com/markedjs/marked, (c) 2018-2026 MarkedJS, (c) 2011-2018 Christopher Jeffrey, MIT License */
// Turns markdown into what each kind of app understands when it is pasted.
//
// The HTML is written here from the parsed markdown, a tag at a time. HTML in the source is
// never passed through, so nothing pasted can add a script, a style or an address of its own.
import { marked } from 'marked';

// Past this many characters a lined-up table wraps in Slack and cannot be read.
const widest = 72;

const styles = {
  table: 'border-collapse:collapse',
  th: 'border:1px solid #b5b0a8;padding:4px 8px;background:#f1efea;font-weight:bold',
  td: 'border:1px solid #b5b0a8;padding:4px 8px',
  code: "font-family:Consolas,'Courier New',monospace",
  pre: "font-family:Consolas,'Courier New',monospace;background:#f6f4ef;padding:8px",
  blockquote: 'margin-left:24px;color:#595959',
  task: 'list-style-type:none',
};

const escape = text => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
// Outside code, markdown keeps an entity such as &amp; as it was typed.
const prose = text => escape(text).replace(/&amp;(#\d+|#x[\da-f]+|[a-z][a-z\d]*);/gi, '&$1;');
const entities = {
  amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ', hellip: '…', ndash: '–', mdash: '—',
  lsquo: '‘', rsquo: '’', ldquo: '“', rdquo: '”', bull: '•', middot: '·', times: '×', deg: '°',
  copy: '©', reg: '®', trade: '™', pound: '£', euro: '€', larr: '←', rarr: '→', uarr: '↑', darr: '↓',
};
const decode = text => text.replace(/&(?:#(\d+)|#x([\da-f]+)|([a-z][a-z\d]*));/gi, (whole, decimal, hex, name) => {
  if (name) return entities[name] ?? whole;
  const code = decimal ? parseInt(decimal, 10) : parseInt(hex, 16);
  return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : whole;
});

// A relative address leads nowhere once the text is in another app.
function address(href) {
  const url = href.replace(/&amp;/g, '&');
  return /^(https?:\/\/|mailto:)/i.test(url) ? url : null;
}

// In a web page of its own, an address beside the page or a heading in it still leads somewhere.
// Browsers drop spaces and control characters from a scheme, so they are dropped before looking.
function pageAddress(href) {
  const url = href.replace(/&amp;/g, '&');
  const scheme = /^([a-z][a-z\d+.-]*):/i.exec(url.replace(/[\u0000-\u0020\u007f-\u009f]+/g, ''));
  return url && (!scheme || /^(https?|mailto|tel)$/i.test(scheme[1])) ? url : null;
}

/** The anchor GitHub gives a heading. `seen` counts the ones already given. */
export function slug(title, seen = new Map()) {
  const base = title.toLowerCase().replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, '').replace(/ /g, '-');
  let name = base;
  while (seen.has(name)) {
    seen.set(base, seen.get(base) + 1);
    name = `${base}-${seen.get(base)}`;
  }
  seen.set(name, 0);
  return name;
}
export const words = tokens => inlineText(tokens, {});

const isBreak = html => /^<br\s*\/?>$/i.test(html.trim());
const withoutTags = html => html.replace(/<!--[\s\S]*?-->/g, '').replace(/<br\s*\/?>/gi, '\n')
  .replace(/<[^>]*>/g, '').split('\n').map(line => line.trim()).filter(Boolean);

// An item's own line, then whatever is nested under it.
function parts(item) {
  const tokens = item.tokens.filter(token => token.type !== 'space');
  // A tight item keeps its box beside the text. A loose one keeps it inside the paragraph.
  const inline = [];
  while (tokens[0]?.type === 'checkbox') inline.push(tokens.shift());
  if (['text', 'paragraph'].includes(tokens[0]?.type)) {
    const own = tokens.shift();
    inline.push(...(own.tokens ?? [own]));
  }
  return { inline: inline.filter(token => token.type !== 'checkbox'), nested: tokens };
}
const box = item => item.task ? (item.checked ? '☑ ' : '☐ ') : '';

const text = value => ({ type: 'text', text: value });
const strong = tokens => ({ type: 'strong', tokens });

// GitHub's callouts, > [!NOTE], become a quote that starts with the word in bold.
function callout(quote) {
  const [first, ...rest] = quote.tokens;
  const start = first?.type === 'paragraph' && first.tokens[0];
  const match = start?.type === 'text' && /^\[!([a-z]+)\][-+]?[ \t]*(\n|$)?/i.exec(start.text);
  if (!match) return quote.tokens;
  const name = match[1][0].toUpperCase() + match[1].slice(1).toLowerCase();
  const own = { ...start, text: start.text.slice(match[0].length) };
  const gap = match[2] === undefined ? text(' ') : { type: 'br' };
  return [{ ...first, tokens: [strong([text(name)]), gap, own, ...first.tokens.slice(1)] }, ...rest];
}

// A table too wide to line up reads better as a short list for each row.
function records(table) {
  return table.rows.flatMap(([name, ...cells]) => [
    { type: 'paragraph', tokens: [strong(name.tokens)] },
    { type: 'list', ordered: false, items: cells.map((cell, i) => ({
      tokens: [{ type: 'text', tokens: [...table.header[i + 1].tokens, text(': '), ...cell.tokens] }],
    })).filter((_, i) => cells[i].text.trim()) },
  ]);
}

// Chinese, Japanese, Korean and emoji take two columns.
const wide = /\p{Emoji_Presentation}|[ᄀ-ᅟ⺀-꓏가-힣豈-﫿︰-﹯＀-｠￠-￦]/u;
const segments = new Intl.Segmenter();
export const columns = line => Array.from(segments.segment(line)).reduce((sum, { segment }) => sum + (wide.test(segment) ? 2 : 1), 0);

function lineUp(table) {
  const cell = ({ tokens }) => inlineText(tokens, {}).replace(/\s*\n\s*/g, ' / ').trim();
  const rows = [table.header, ...table.rows].map(row => row.map(cell));
  const widths = table.header.map((_, i) => Math.max(3, ...rows.map(row => columns(row[i]))));
  const lines = rows.map(row => row.map((value, i) => {
    const space = widths[i] - columns(value);
    const before = table.align[i] === 'right' ? space : table.align[i] === 'center' ? space >> 1 : 0;
    return ' '.repeat(before) + value + ' '.repeat(space - before);
  }).join('  ').trimEnd());
  lines.splice(1, 0, widths.map(width => '-'.repeat(width)).join('  '));
  return { lines, width: widths.reduce((sum, width) => sum + width + 2, -2) };
}

/* HTML */

function inlineHtml(tokens, to) {
  return tokens.map(token => {
    switch (token.type) {
      case 'strong': return to.page ? `<strong>${inlineHtml(token.tokens, to)}</strong>` : `<b>${inlineHtml(token.tokens, to)}</b>`;
      case 'em': return to.page ? `<em>${inlineHtml(token.tokens, to)}</em>` : `<i>${inlineHtml(token.tokens, to)}</i>`;
      // Word can take <del> for a tracked change.
      case 'del': return `<s>${inlineHtml(token.tokens, to)}</s>`;
      case 'codespan': return `<code${to.style('code')}>${escape(token.text)}</code>`;
      case 'br': return '<br>';
      case 'html': return isBreak(token.text) ? '<br>' : '';
      case 'escape': return escape(token.text);
      case 'link': {
        const url = (to.page ? pageAddress : address)(token.href);
        const label = inlineHtml(token.tokens, { ...to, linked: true });
        return url && !to.linked ? `<a href="${escape(url)}">${label}</a>` : label;
      }
      case 'image': {
        const url = (to.page ? pageAddress : address)(token.href);
        if (to.page && !to.preview && url) return `<img src="${escape(url)}" alt="${prose(token.text)}">`;
        const label = prose(token.text || 'image');
        return url && !to.linked ? `<a href="${escape(url)}">${label}</a>` : label;
      }
      case 'checkbox': return '';
      default: return token.tokens ? inlineHtml(token.tokens, to) : prose(token.text ?? '').replace(/\n/g, ' ');
    }
  }).join('');
}

function tableHtml(table, to) {
  const row = (cells, tag) => '<tr>' + cells.map((cell, i) => {
    const align = table.align[i];
    return `<${tag}${align ? ` align="${align}"` : ''}${to.style(tag)}>${inlineHtml(cell.tokens, to)}</${tag}>`;
  }).join('') + '</tr>';
  return `<table${to.style('table')}><thead>${row(table.header, 'th')}</thead><tbody>${
    table.rows.map(cells => row(cells, 'td')).join('')}</tbody></table>`;
}

function blockHtml(tokens, to) {
  return tokens.map(token => {
    switch (token.type) {
      case 'heading': {
        const body = inlineHtml(token.tokens, to);
        if (to.slack) return `<p><b>${body}</b></p>`;
        // The site's own page has names of its own, so a preview keeps its anchors apart from them.
        const id = to.page ? ` ${to.preview ? 'data-anchor' : 'id'}="${escape(slug(words(token.tokens), to.seen))}"` : '';
        return `<h${token.depth}${id}>${body}</h${token.depth}>`;
      }
      case 'paragraph':
      case 'text': return `<p>${inlineHtml(token.tokens ?? [token], to)}</p>`;
      case 'code': {
        const language = /^[\w+#.-]+/.exec(token.lang ?? '')?.[0];
        if (to.page) return `<pre${to.preview && language ? ` data-language="${language}"` : ''}><code${language ? ` class="language-${language}"` : ''}>${escape(token.text)}\n</code></pre>`;
        return `<pre${to.style('pre')}>${escape(token.text)}</pre>`;
      }
      case 'blockquote': return `<blockquote${to.style('blockquote')}>${blockHtml(callout(token), to)}</blockquote>`;
      case 'hr': return to.slack ? '<p>———</p>' : '<hr>';
      case 'list': {
        const tag = token.ordered ? 'ol' : 'ul';
        const start = token.ordered && token.start !== 1 ? ` start="${token.start}"` : '';
        return `<${tag}${start}>${token.items.map(item => {
          const { inline, nested } = parts(item);
          const tick = !to.page || !item.task ? box(item) : `<input type="checkbox" disabled${item.checked ? ' checked' : ''}> `;
          return `<li${item.task ? to.style('task') : ''}>${tick}${inlineHtml(inline, to)}${blockHtml(nested, to)}</li>`;
        }).join('')}</${tag}>`;
      }
      case 'table': {
        if (!to.slack) return tableHtml(token, to);
        const { lines, width } = lineUp(token);
        return width > widest ? blockHtml(records(token), to) : `<pre>${escape(lines.join('\n'))}</pre>`;
      }
      case 'html': {
        const lines = withoutTags(token.text);
        return lines.length ? `<p>${lines.map(prose).join('<br>')}</p>` : '';
      }
      default: return '';
    }
  }).join('');
}

/* Text: plain, or with the marks Slack uses */

function inlineText(tokens, marks) {
  const wrap = (mark, token) => {
    const body = inlineText(token.tokens, marks);
    return mark && body.trim() ? mark + body + mark : body;
  };
  return tokens.map(token => {
    switch (token.type) {
      case 'strong': return wrap(marks.strong, token);
      case 'em': return wrap(marks.em, token);
      case 'del': return wrap(marks.del, token);
      case 'codespan': return (marks.code ?? '') + token.text + (marks.code ?? '');
      case 'br': return '\n';
      case 'html': return isBreak(token.text) ? '\n' : '';
      case 'escape': return token.text;
      case 'link':
      case 'image': {
        const label = token.type === 'image' ? decode(token.text || 'image') : inlineText(token.tokens, marks);
        const url = address(token.href);
        return !url || url === label || url === 'mailto:' + label || label.includes(url) ? label : `${label} (${url})`;
      }
      case 'checkbox': return '';
      default: return token.tokens ? inlineText(token.tokens, marks) : decode(token.text ?? '').replace(/\n/g, ' ');
    }
  }).join('');
}

const indent = (block, by) => block.replace(/^(?=.)/gm, by);

function blockText(tokens, marks, depth = 0) {
  return tokens.map(token => {
    switch (token.type) {
      case 'heading': {
        // Bold inside a bold heading would close it.
        const body = inlineText(token.tokens, { ...marks, strong: '' });
        return (marks.strong ?? '') + body + (marks.strong ?? '');
      }
      case 'paragraph':
      case 'text': return inlineText(token.tokens ?? [token], marks);
      case 'code': return marks.fence ? `${marks.fence}\n${token.text}\n${marks.fence}` : token.text;
      case 'blockquote': return indent(blockText(callout(token), marks), marks.quote ?? '  ');
      case 'hr': return '———';
      case 'list': return token.items.map((item, i) => {
        const { inline, nested } = parts(item);
        const bullet = token.ordered ? `${token.start + i}. ` : item.task ? '' : depth % 2 ? '◦ ' : '• ';
        const own = bullet + box(item) + inlineText(inline, marks).replace(/\n/g, '\n' + ' '.repeat(bullet.length));
        const below = blockText(nested, marks, depth + 1);
        return below ? own + '\n' + indent(below, '    ') : own;
      }).join('\n');
      case 'table': {
        const { lines, width } = lineUp(token);
        if (width > widest) return blockText(records(token), marks);
        return marks.fence ? `${marks.fence}\n${lines.join('\n')}\n${marks.fence}` : lines.join('\n');
      }
      case 'html': return withoutTags(token.text).map(decode).join('\n');
      default: return '';
    }
  }).filter(Boolean).join('\n\n');
}

/* What is taken off before reading */

// An assistant asked for markdown often puts the whole answer in a ```markdown block.
function unwrap(source) {
  const match = /^\s*(`{3,}|~{3,})(?:markdown|md)[ \t]*\n([\s\S]*)\n\1\s*$/i.exec(source);
  if (!match) return source;
  // A bare fence first means that the block ended there, and the last fence closes another.
  const inner = /^ {0,3}(?:`{3,}|~{3,})(.*)$/m.exec(match[2]);
  return inner && !inner[1].trim() ? source : match[2];
}
export const withoutFrontMatter = source => source.replace(/^---[ \t]*\n(?=[\w-]+[ \t]*:)[\s\S]*?\n(?:---|\.\.\.)[ \t]*(?:\n|$)/, '');

const plain = {};
const slack = { strong: '*', em: '_', del: '~', code: '`', fence: '```', quote: '> ' };
// The page's own style sheet takes the bullet from a task, as the copy does for itself.
const classed = name => name === 'task' ? ' class="task"' : '';
const styled = name => styles[name] ? ` style="${styles[name]}"` : '';

const read = source => marked.lexer(tidy(source), { gfm: true });
/** Line endings made the same, so that every tool counts the same lines. */
export const tidy = source => source.replace(/^\ufeff/, '').replace(/\r\n?/g, '\n');

/** A whole document as a web page: `html` to keep, and `preview` to show on this one. */
export function page(source) {
  const tokens = read(withoutFrontMatter(tidy(source)));
  const make = preview => blockHtml(tokens, { page: true, preview, seen: new Map(), style: classed });
  return { html: make(false), preview: make(true) };
}

/**
 * `kind` is `document`, `slack` or `plain`. `html` and `text` go on the clipboard together, and
 * the app that is pasted into takes the one it wants. `preview` is the HTML without its styles,
 * which the site's security policy would refuse.
 */
export function convert(source, kind) {
  const tokens = read(withoutFrontMatter(unwrap(tidy(source))));
  if (kind === 'plain') return { text: blockText(tokens, plain) };
  const to = { slack: kind === 'slack', style: kind === 'slack' ? () => '' : classed };
  return {
    text: blockText(tokens, to.slack ? slack : plain),
    // Slack brings its own look to everything it accepts.
    html: '<meta charset="utf-8">' + blockHtml(tokens, to.slack ? to : { ...to, style: styled }),
    preview: blockHtml(tokens, to),
  };
}
