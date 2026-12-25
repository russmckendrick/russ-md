const copy = document.querySelector('#copy');
const message = document.querySelector('output');
let clear;
copy.onclick = async () => {
  const command = document.querySelector('.command code');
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
  // The sheets share 3.6px however many there are. The cover is at 4px, in style.css.
  sheet.style.setProperty('--depth', (notes.length - index) / notes.length * 3.6 + 'px');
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

// The Mermaid and Markdown pages each show what they are written as.
for (const source of page.querySelectorAll('.source')) {
  const text = page.querySelector('#' + source.getAttribute('aria-controls'));
  source.onclick = () => {
    text.hidden = !text.hidden;
    source.nextElementSibling.hidden = !text.hidden;
    source.setAttribute('aria-expanded', !text.hidden);
    source.textContent = text.hidden ? 'Show source' : 'Show ' + source.dataset.shown;
  };
}

// Earlier versions: choosing a change shows what it did.
const changes = page.querySelectorAll('.changes button');
for (const change of changes) {
  change.onclick = () => {
    for (const other of changes) {
      other.setAttribute('aria-pressed', other === change);
      page.querySelector('#' + other.getAttribute('aria-controls')).hidden = other !== change;
    }
  };
}

// Links: one saved page is open at a time, at the words that were highlighted.
const savedLinks = page.querySelectorAll('.saved button');
for (const link of savedLinks) {
  link.onclick = () => {
    for (const other of savedLinks) {
      const open = other === link && link.getAttribute('aria-expanded') === 'false';
      page.querySelector('#' + other.getAttribute('aria-controls')).hidden = !open;
      if (other !== link) other.setAttribute('aria-expanded', false);
    }
    link.setAttribute('aria-expanded', link.getAttribute('aria-expanded') === 'false');
  };
}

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

// Keep the enlarged image and the preview in the same appearance as the page.
const switcher = document.querySelector('.switcher');
const previews = switcher.querySelectorAll('button');
const systemDark = matchMedia('(prefers-color-scheme: dark)');
function syncPreview() {
  const theme = document.documentElement.dataset.theme;
  const dark = theme === 'dark' || (theme === 'system' && systemDark.matches);
  for (const preview of document.querySelectorAll('.window')) {
    const source = preview.querySelector('source');
    source.media = dark ? 'all' : 'not all';
    preview.href = dark ? source.srcset : preview.querySelector('img').src;
  }
}
new MutationObserver(syncPreview).observe(document.documentElement, {attributeFilter:['data-theme']});
systemDark.addEventListener('change', syncPreview);
syncPreview();
// Move the selection between buttons of different widths, including after resizing.
function segments(group, select) {
  const buttons = [...group.querySelectorAll('button')];
  function place() {
    const active = group.querySelector('[aria-pressed=true]');
    group.style.setProperty('--left', active.offsetLeft + 'px');
    group.style.setProperty('--width', active.offsetWidth + 'px');
  }
  buttons.forEach((button, index) => {
    button.onclick = () => {
      if (button.getAttribute('aria-pressed') === 'true') return;
      for (const item of buttons) item.setAttribute('aria-pressed', item === button);
      place();
      select(button, index);
    };
  });
  group.hidden = false;
  place();
  new ResizeObserver(place).observe(group);
}

segments(switcher, button => {
  for (const item of previews) {
    document.getElementById(item.getAttribute('aria-controls')).hidden = item !== button;
  }
});
