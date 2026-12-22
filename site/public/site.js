const copy = document.querySelector('#copy');
const message = document.querySelector('output');
let clear;
copy.onclick = async () => {
  const command = document.querySelector('code');
  try {
    await navigator.clipboard.writeText(command.textContent);
    message.textContent = 'Copied';
  } catch {
    window.getSelection().selectAllChildren(command);
    message.textContent = 'Press ⌘C to copy';
  }
  clearTimeout(clear);
  clear = setTimeout(() => message.textContent = '', 2500);
};

const book = document.querySelector('.book');
const page = document.querySelector('#page');
const cover = document.querySelector('.cover');
function openNote(open) {
  book.classList.toggle('open', open);
  cover.setAttribute('aria-expanded', open);
  cover.setAttribute('aria-label', open ? 'Close sample note' : 'Open sample note');
  page.inert = !open;
  const note = notes[current];
  const target = open ? note.querySelector("input, button") || note : cover;
  target.focus({preventScroll: true});
}
cover.disabled = false;
cover.onclick = () => openNote(page.inert);
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && !page.inert) openNote(false);
});

const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const scene = document.querySelector('.scene');
scene.onpointermove = event => {
  if (event.pointerType !== 'mouse' || reduced.matches) return;
  const rect = scene.getBoundingClientRect();
  book.style.setProperty('--x', (0.5 - (event.clientY - rect.top) / rect.height) * 22 + 'deg');
  book.style.setProperty('--y', ((event.clientX - rect.left) / rect.width - 0.5) * 26 + 'deg');
};
scene.onpointerleave = () => {
  book.style.removeProperty('--x');
  book.style.removeProperty('--y');
};

const colours = document.querySelectorAll('.palette button');
for (const button of colours) {
  button.setAttribute('aria-pressed', button.hasAttribute('aria-pressed'));
  button.onclick = () => {
    for (const colour of colours) colour.setAttribute('aria-pressed', button === colour);
    book.style.setProperty('--cloth', getComputedStyle(button).getPropertyValue('--cloth'));
    if (!reduced.matches) {
      book.animate([{translate: '0 0'}, {translate: '0 -4%', rotate: '-4deg'}, {translate: '0 0'}],
        {duration: 520, easing: 'ease-in-out'});
    }
  };
}
for (const control of [copy, document.querySelector('.hint'), document.querySelector('.palette')]) control.hidden = false;

const notes = Array.from(page.querySelectorAll('article'));
// Each sheet keeps its own note, footer and reverse side throughout a turn.
const navigation = page.querySelector('#navigation');
const sheets = notes.map((note, index) => {
  const sheet = document.createElement('div');
  sheet.className = 'sheet';
  sheet.style.setProperty('--depth', (notes.length - index) * 0.6 + 'px');
  const face = document.createElement('div');
  face.className = 'face';
  note.replaceWith(sheet);
  note.hidden = false;
  sheet.append(face);
  face.append(note, navigation.content.cloneNode(true));
  face.querySelector('span[aria-live]').textContent = `${index + 1} / ${notes.length}`;
  face.querySelector('.prev').onclick = () => turn(-1);
  face.querySelector('.next').onclick = () => turn(1);
  face.querySelector('.close').onclick = () => openNote(false);
  return sheet;
});
let current = 0;
function showPage(index) {
  current = index;
  sheets.forEach((sheet, i) => {
    sheet.inert = i !== current;
    sheet.classList.toggle('turned', i < current);
  });
}
showPage(0);

function turn(direction) {
  showPage((current + direction + notes.length) % notes.length);
  const control = sheets[current].querySelector(direction > 0 ? '.next' : '.prev');
  control.focus({preventScroll: true});
}

for (const shortcut of scene.querySelectorAll('.shortcut')) {
  shortcut.hidden = false;
  shortcut.onclick = () => {
    showPage(notes.indexOf(document.getElementById(shortcut.getAttribute('aria-controls'))));
    openNote(true);
  };
}

page.onkeydown = event => {
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    event.preventDefault();
    turn(event.key === 'ArrowRight' ? 1 : -1);
  }
};

const source = page.querySelector('#source');
const markdown = page.querySelector('#markdown');
source.onclick = () => {
  markdown.hidden = !markdown.hidden;
  page.querySelector('.chart').hidden = !markdown.hidden;
  source.setAttribute('aria-expanded', !markdown.hidden);
  source.textContent = markdown.hidden ? 'Show source' : 'Show diagram';
};

// Explore: choosing a note picks out its links and says what they are.
const dots = Array.from(page.querySelectorAll('.map button'));
const lines = Array.from(page.querySelectorAll('.map path'));
const list = new Intl.ListFormat('en-GB');
function explore(dot) {
  const name = dot.dataset.note;
  const titles = names => list.format(names.map(name => dots.find(d => d.dataset.note === name).textContent));
  const to = lines.filter(l => l.dataset.from === name).map(l => l.dataset.to);
  const from = lines.filter(l => l.dataset.to === name).map(l => l.dataset.from);
  for (const other of dots) {
    other.setAttribute('aria-pressed', other === dot);
    other.classList.toggle('near', to.includes(other.dataset.note) || from.includes(other.dataset.note));
  }
  for (const line of lines) line.classList.toggle('on', [line.dataset.from, line.dataset.to].includes(name));
  page.querySelector('#links').textContent = [
    to.length && 'Links to ' + titles(to) + '.',
    from.length && titles(from) + (from.length > 1 ? ' link here.' : ' links here.'),
  ].filter(Boolean).join(' ');
}
for (const dot of dots) dot.onclick = () => explore(dot);
explore(dots.find(dot => dot.getAttribute('aria-pressed') === 'true'));

const callout = page.querySelector('.callout');
const kinds = page.querySelectorAll('.kinds button');
for (const kind of kinds) {
  kind.onclick = () => {
    for (const other of kinds) other.setAttribute('aria-pressed', other === kind);
    callout.className = 'callout ' + kind.className;
    callout.querySelector('b').textContent = kind.ariaLabel;
    callout.querySelector('p').textContent = kind.dataset.text;
    page.querySelector('#quoted').textContent = `> [!${kind.ariaLabel.toUpperCase()}]\n> ${kind.dataset.text}`;
  };
}
