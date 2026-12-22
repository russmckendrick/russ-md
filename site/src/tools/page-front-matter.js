import { complaint, readMatter, write } from './matter.js';
import { $, choices, copy, intake, kept, say } from './window.js';

const box = $('matter'), today = new Date();
const local = [today.getFullYear(), today.getMonth() + 1, today.getDate()].map(part => String(part).padStart(2, '0')).join('-');
let data = { title: 'A walk along the coast', date: local, tags: ['walks', 'notes'], description: '', draft: true }, format = 'yaml';
try { data = JSON.parse(kept.get('matter')) ?? data; } catch { /* the sample will do */ }

const grow = () => { box.style.height = 'auto'; box.style.height = box.scrollHeight + 'px'; };
const judge = () => { $('complaint').textContent = complaint(data); };
function fields() {
  $('title').value = data.title ?? '';
  // A date with a time has more in it than the field can hold, and is kept until the field is used.
  $('date').value = /^\d{4}-\d\d-\d\d/.exec(data.date ?? '')?.[0] ?? '';
  $('tags').value = Array.isArray(data.tags) ? data.tags.join(', ') : data.tags ?? '';
  $('description').value = data.description ?? '';
  $('draft').checked = data.draft === true;
}
function block() {
  box.value = write(data, format);
  $('language').textContent = format;
  kept.set('matter', JSON.stringify(data));
  grow();
  judge();
}
$('details').addEventListener('submit', event => event.preventDefault());
$('details').addEventListener('input', event => {
  const { id, value, checked } = event.target;
  if (id === 'matter') {
    grow();
    try {
      const made = readMatter(value);
      data = made.data;
      if (made.format !== format) { format = made.format; list.mark(format); $('language').textContent = format; }
      kept.set('matter', JSON.stringify(data));
      fields();
      judge();
    } catch (error) {
      $('complaint').textContent = error.message.split('\n')[0];
    }
    return;
  }
  data[id] = id === 'tags' ? value.split(',').map(tag => tag.trim().replace(/^#/, '')).filter(Boolean) : id === 'draft' ? checked : value;
  block();
});
const list = choices('matter.format', choice => { format = choice; block(); });
list.mark = choice => { for (const item of document.querySelectorAll('[data-choice]')) item.setAttribute('aria-pressed', item.dataset.choice === choice); kept.set('matter.format', choice); };
fields();
list.set(list.first);
document.fonts?.ready.then(grow);
addEventListener('resize', grow);
$('copy').addEventListener('click', event => copy({ text: box.value + '\n' }, event.currentTarget));
intake({
  take(text) {
    try {
      const made = readMatter(text), before = data, was = format;
      data = made.data;
      fields();
      list.set(made.format);
      say('Read the front matter.', () => { data = before; fields(); list.set(was); });
    } catch (error) { say(error.message.split('\n')[0]); }
  },
  start() { const before = data; data = { title: '', date: local, tags: [], description: '', draft: false }; fields(); block(); $('title').focus(); say('Cleared.', () => { data = before; fields(); block(); }); },
});
