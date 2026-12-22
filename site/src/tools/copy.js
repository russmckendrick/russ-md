import { convert } from './convert.js';

const find = id => document.getElementById(id);
const source = find('source'), result = find('result'), copy = find('copy-result'), status = find('status');
const form = source.form;

const hints = {
  document: 'Headings, lists, links and tables keep their formatting. Use Paste, not Paste and Match Style.',
  slack: 'Headings become bold. Tables become lined-up text, or a list for each row when they are wide.',
  plain: 'The markdown symbols are taken out and tables are lined up with spaces.',
};
const example = `## Moving the photo library

The move takes **about two hours**, most of it copying. *Do this first:* check there is [enough space](https://support.apple.com/guide/photos/welcome/mac).

1. Quit Photos on every Mac
2. Copy the library to the new disk
   - Leave the original where it is
   - Do not open either copy yet
3. Hold \`⌥\` while opening Photos, and choose the copy

| Step | Time | Can be undone |
|------|-----:|:-------------:|
| Copy | 90 min | Yes |
| Check | 20 min | Yes |
| Delete the original | 1 min | **No** |

- [x] Back up
- [ ] Copy the library

> [!WARNING]
> Keep the original until you have checked the copy.

\`\`\`sh
du -sh ~/Pictures
\`\`\`
`;

let ready;
const kind = () => form.elements.kind.value;

function show() {
  ready = convert(source.value, kind());
  const empty = !ready.text.trim();
  if (empty) {
    result.replaceChildren('What will be copied appears here.');
  } else if (ready.preview === undefined) {
    const block = document.createElement('pre');
    block.textContent = ready.text;
    result.replaceChildren(block);
  } else {
    result.innerHTML = ready.preview;
    // Following a link here would lose what was pasted.
    for (const link of result.querySelectorAll('a')) Object.assign(link, { target: '_blank', rel: 'noopener noreferrer' });
  }
  result.className = 'result ' + (empty ? 'empty' : kind());
  find('hint').textContent = hints[kind()];
  find('clear').hidden = !source.value;
  find('example').hidden = !!source.value;
  copy.disabled = empty;
  copy.textContent = 'Copy';
  status.textContent = '';
}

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
  selection.selectAllChildren(result);
  try {
    return document.execCommand('copy') && filled;
  } catch {
    return false;
  } finally {
    document.removeEventListener('copy', fill, true);
    selection.removeAllRanges();
  }
}
async function put(value) {
  if (copyCommand(value)) return true;
  try {
    const types = { 'text/plain': new Blob([value.text], { type: 'text/plain' }) };
    if (value.html) types['text/html'] = new Blob([value.html], { type: 'text/html' });
    await navigator.clipboard.write([new ClipboardItem(types)]);
    return true;
  } catch {
    return false;
  }
}

let reset;
copy.addEventListener('click', async () => {
  const value = ready;
  const done = await put(value);
  if (value !== ready) return;
  clearTimeout(reset);
  copy.textContent = done ? 'Copied' : 'Copy';
  status.textContent = done ? 'Copied. Paste it into the other app.' : 'The browser did not allow the copy. Select the text above and copy it.';
  if (done) reset = setTimeout(() => { copy.textContent = 'Copy'; }, 2500);
});
source.addEventListener('input', show);
form.addEventListener('change', show);
form.addEventListener('submit', event => event.preventDefault());
find('example').addEventListener('click', () => { source.value = example; show(); source.focus(); source.setSelectionRange(0, 0); source.scrollTop = 0; });
find('clear').addEventListener('click', () => { source.value = ''; show(); source.focus(); });

form.hidden = false;
show();
// A phone would open its keyboard over the page.
if (matchMedia('(hover: hover)').matches) source.focus({ preventScroll: true });
