import { sample } from './release-demo.mjs';

const demo = document.querySelector('.playground');
const list = demo.querySelector('ul');
const log = demo.querySelector('.messages');
const form = demo.querySelector('form');
const field = form.querySelector('input');
const access = demo.querySelector('select');
let note;

function bubble(text, who) {
  const line = document.createElement('p');
  line.className = who;
  line.textContent = text;
  log.append(line);
  if (log.children.length > 32) log.firstElementChild.remove();
  log.scrollTop = log.scrollHeight;
}

function draw() {
  note.tasks.forEach(({text, done}, index) => {
    let row = list.children[index];
    if (!row) {
      row = document.createElement('li');
      row.textContent = text;
      list.append(row);
      list.scrollTop = list.scrollHeight;
    }
    if (row.classList.contains('done') !== done) list.scrollTop = row.offsetTop;
    row.classList.toggle('done', done);
  });
}

function send(text) {
  if (!text.trim()) return;
  bubble(text, 'question');
  bubble(note.reply(text, access.value), 'answer');
  draw();
}

function reset() {
  note = sample();
  list.replaceChildren();
  log.replaceChildren();
  field.value = '';
  access.value = 'add';
  draw();
  send('When do we deploy?');
}

form.onsubmit = event => {
  event.preventDefault();
  send(field.value);
  field.value = '';
  field.focus();
};
for (const button of demo.querySelectorAll('.prompts button')) button.onclick = () => send(button.textContent);
access.onchange = () => bubble('Access changed to ' + access.selectedOptions[0].textContent, 'status');
demo.querySelector('#restart').onclick = reset;
demo.hidden = false;
reset();
