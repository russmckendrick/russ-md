// Looks for what is wrong with the links and headings of a document, without fetching anything.
import { marked } from 'marked';
import { slug, tidy, words } from './convert.js';

/**
 * `findings` are `{ kind, text, line, why }`, `headings` are `{ text, anchor, depth, line }`, both in the
 * order of the document. Lines count from 1.
 */
export function inspect(source) {
  const text = tidy(source);
  // Front matter is blanked, not removed, so that the lines after it keep their numbers.
  const body = text.replace(/^---[ \t]*\n(?=[\w-]+[ \t]*:)[\s\S]*?\n(?:---|\.\.\.)[ \t]*(?=\n|$)/, block => block.replace(/[^\n]/g, ''));
  const starts = [0];
  for (let i = body.indexOf('\n'); i >= 0; i = body.indexOf('\n', i + 1)) starts.push(i + 1);
  const lineAt = offset => {
    let low = 0, high = starts.length - 1;
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      if (starts[middle] <= offset) low = middle; else high = middle - 1;
    }
    return low + 1;
  };

  const headings = [], links = [], findings = [], anchors = new Set(['', 'top']), seen = new Map(), bases = new Map();
  const add = (kind, value, at, why) => findings.push({ kind, text: value, line: lineAt(at), why });
  let blockStart = 0, from = 0;
  // Tokens do not say where they are. Each is looked for after the one before it.
  const place = token => {
    const found = body.indexOf(token.raw, from);
    const at = found < 0 ? from : found;
    from = at;
    return at;
  };
  const walk = tokens => {
    for (const token of tokens) {
      const at = place(token);
      if (token.type === 'heading') {
        const title = words(token.tokens), base = slug(title), anchor = slug(title, seen), line = lineAt(at);
        if (bases.has(base)) add('Repeated heading', title, at, `Also on line ${bases.get(base)}. This one's anchor is #${anchor}.`);
        else bases.set(base, line);
        anchors.add(anchor);
        headings.push({ text: title, anchor, depth: token.depth, line });
      } else if (token.type === 'image') {
        if (!token.text.trim()) add('Image without a description', token.href, at, 'Put a few words between the square brackets.');
        links.push([token.href, at]);
      } else if (token.type === 'link') {
        links.push([token.href, at]);
      } else if (token.type === 'html') {
        for (const [, name] of token.raw.matchAll(/\b(?:id|name)\s*=\s*["']([^"']+)["']/gi)) anchors.add(name);
      } else if (token.type === 'text' && !token.tokens && /\[[^\]\n]+\]\([^)\n]*$/m.test(token.raw)) {
        add('Unfinished link', token.raw.match(/\[[^\]\n]+\]\([^)\n]*$/m)[0], at, 'There is no closing bracket.');
      }
      if (token.type === 'image') { /* its text is not another link */ }
      else if (token.type === 'list') walk(token.items);
      else if (token.type === 'table') for (const row of [token.header, ...token.rows]) for (const cell of row) walk(cell.tokens);
      else if (token.tokens) walk(token.tokens);
      if (token.type !== 'list' && !token.tokens) from = Math.max(from, at + token.raw.length);
    }
  };
  for (const token of marked.lexer(body, { gfm: true })) {
    from = blockStart;
    walk([token]);
    blockStart += token.raw.length;
  }

  for (const [href, at] of links) {
    if (!href.trim()) { add('Empty link', '(nothing)', at, 'It has no address.'); continue; }
    if (/^[a-z][a-z\d+.-]*:/i.test(href)) {
      const [scheme] = href.toLowerCase().split(':');
      if (!['http', 'https', 'mailto', 'tel'].includes(scheme)) add('Unusual address', href, at, `Most places will not open a ${scheme}: link.`);
      else if (scheme.startsWith('http') && !URL.canParse(href)) add('Broken address', href, at, 'A browser cannot read this address.');
    } else if (href.startsWith('#')) {
      let name = href.slice(1);
      try { name = decodeURIComponent(name); } catch { /* as it is written */ }
      if (!anchors.has(name)) {
        const like = slug(name.replace(/[-_]+/g, ' '));
        const near = headings.find(({ anchor }) => anchor === like)
          ?? headings.find(({ anchor }) => like.length > 3 && (anchor.startsWith(like) || like.startsWith(anchor) || anchor.endsWith(like) || like.endsWith(anchor)));
        add('Missing heading', href, at, near ? `There is #${near.anchor}, for “${near.text}”.` : 'No heading here has this anchor.');
      }
    }
  }
  findings.sort((a, b) => a.line - b.line);
  return { findings, headings, links: links.length, words: (withoutMarks(body).match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) ?? []).length };
}
const withoutMarks = text => text.replace(/\]\([^)\n]*\)/g, ']').replace(/<[^>\n]*>/g, '');
