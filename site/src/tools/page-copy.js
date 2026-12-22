import { convert } from './convert.js';
import { answer } from './samples.js';
import { $, choices, copy, intake, modes, note, openLinksBeside } from './window.js';

let ready, kind;
const read = $('read');
const show = text => {
  ready = convert(text, kind);
  const empty = !ready.text.trim();
  read.className = 'doc as-' + kind;
  if (empty) read.innerHTML = '<p class="nothing">Nothing here yet. Paste some markdown.</p>';
  else if (ready.preview === undefined) read.replaceChildren(Object.assign(document.createElement('pre'), { textContent: ready.text }));
  else read.innerHTML = ready.preview;
  openLinksBeside(read);
  $('copy').disabled = empty;
};
const doc = note({ key: 'note', sample: answer, changed: show });
const view = modes('read', 'copy.mode');
const list = choices('copy.kind', choice => { kind = choice; doc.refresh(); if (!view.shows('read')) view.set('read'); });
kind = list.first;
{
  const { get } = view, before = get();
  list.set(kind);
  view.set(before);
}
$('copy').addEventListener('click', event => copy({ ...ready, said: { document: 'Copied. Paste it into Word, Google Docs or an email.', slack: 'Copied. Paste it into a Slack message.', plain: 'Copied as plain text.' }[kind] }, event.currentTarget));
intake({
  take(text) { doc.replace(text, 'Replaced what was here.'); if (!view.shows('read')) view.set('read'); },
  start() { doc.replace('', 'Cleared.'); view.set('source'); $('source').focus(); },
});
