// The usual fault in a flowchart that will not draw, above all one written by an assistant, is a
// label with brackets or other marks in it and no quotes round it.
const shapes = [['([', '])'], ['[[', ']]'], ['[(', ')]'], ['((', '))'], ['{{', '}}'], ['[', ']'], ['(', ')'], ['{', '}']];
const troublesome = /[()[\]{}<>:;"#&@]|\\n/;

function label(text) {
  const inner = text.trim();
  if (!inner || /^".*"$/.test(inner) || /^[/\\].*[/\\]$/.test(inner) || !troublesome.test(inner.replace(/<br\s*\/?>/gi, ''))) return null;
  return `"${inner.replace(/^"|"$/g, '').replace(/"/g, '#quot;').replace(/\\n/g, '<br>')}"`;
}

function mendLine(line) {
  let out = '', i = 0;
  while (i < line.length) {
    // A label opens straight after the name of its node, or as |a word on an arrow|.
    const opens = /[\w-]$/.test(line.slice(0, i)) && shapes.find(([open]) => line.startsWith(open, i));
    if (opens) {
      const [open, close] = opens;
      // The label ends at the last closing mark before the next arrow or the end of the line.
      const rest = line.slice(i + open.length);
      const next = rest.search(/\s*(?:--|==|-\.|~~~|&\s+\w|:::|;\s*$)/);
      const end = (next < 0 ? rest : rest.slice(0, next)).lastIndexOf(close);
      if (end >= 0) {
        out += open + (label(rest.slice(0, end)) ?? rest.slice(0, end)) + close;
        i += open.length + end + close.length;
        continue;
      }
    }
    if (line[i] === '|') {
      const end = line.indexOf('|', i + 1);
      if (end > 0) {
        const inner = line.slice(i + 1, end);
        out += `|${label(inner) ?? inner}|`;
        i = end + 1;
        continue;
      }
    }
    out += line[i++];
  }
  return out;
}

/** A diagram, and what is round it: it may have been brought with its fence. */
export function unfenced(source) {
  const [, before, body, after] = /^(\s*```(?:mermaid)?[ \t]*\n)([\s\S]*?)(\n?```\s*)$/.exec(source) ?? [, '', source, ''];
  return { before, body, after };
}

/** The same flowchart with its labels quoted, or null where there is nothing to do. */
export function mend(source) {
  const text = unfenced(source).body;
  if (!/^\s*(?:%%[^\n]*\n\s*)*(?:flowchart|graph)\b/.test(text)) return text === source ? null : text;
  const mended = text.split('\n').map(line => /^\s*(?:%%|flowchart|graph|subgraph|end\b|style|classDef|class|click|linkStyle|direction)/.test(line) ? line : mendLine(line)).join('\n');
  return mended === source ? null : mended;
}
