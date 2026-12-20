const theme = document.querySelector('#theme');
const system = matchMedia('(prefers-color-scheme: dark)');
function setDark(dark) {
  document.documentElement.style.colorScheme = dark ? 'dark' : 'light';
  theme.setAttribute('aria-pressed', dark);
}
setDark(system.matches);
system.onchange = event => setDark(event.matches);
theme.onclick = () => setDark(theme.getAttribute('aria-pressed') !== 'true');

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
const closeBook = document.querySelector('#close');
function openNote(open) {
  finishTurn();
  book.classList.toggle('open', open);
  cover.setAttribute('aria-expanded', open);
  cover.setAttribute('aria-label', open ? 'Close sample note' : 'Open sample note');
  page.inert = !open;
  const note = page.querySelector("article:not([hidden])");
  const target = open ? note.querySelector("input, button") || note : cover;
  target.focus({preventScroll: true});
}
cover.disabled = false;
cover.onclick = () => openNote(page.inert);
closeBook.onclick = () => openNote(false);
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
for (const control of [theme, copy, document.querySelector('.hint'), document.querySelector('.palette')]) control.hidden = false;

const notes = Array.from(page.querySelectorAll('article'));
const count = page.querySelector('.turn span');
let current = 0;
// Keep the outgoing sheet in place until the turn finishes. Settle it
// synchronously if another click arrives before the animation ends.
let finishTurn = () => {};
function showPage(index, direction) {
  finishTurn();
  const previous = notes[current];
  const next = notes[index];
  current = index;
  next.hidden = false;
  next.scrollTop = 0;
  count.textContent = `${current + 1} / ${notes.length}`;
  if (!direction || reduced.matches || previous === next) {
    previous.hidden = previous !== next;
    return;
  }

  previous.inert = true;
  const sheet = direction > 0 ? previous : next;
  sheet.classList.add('turning');
  const flip = sheet.animate([
    { transform: 'rotateY(0deg)', boxShadow: '0 0 0 #38240d00' },
    { transform: 'rotateY(-92deg)', boxShadow: '12px 0 24px #38240d40' }
  ], {
    direction: direction > 0 ? 'normal' : 'reverse',
    duration: 460,
    easing: 'cubic-bezier(.25, .45, .55, 1)',
    fill: 'both',
  });
  finishTurn = () => {
    flip.onfinish = null;
    flip.cancel();
    sheet.classList.remove('turning');
    previous.hidden = true;
    previous.inert = false;
    finishTurn = () => {};
  };
  flip.onfinish = finishTurn;
}
function turn(direction) {
  showPage((current + direction + notes.length) % notes.length, direction);
}

for (const shortcut of scene.querySelectorAll('.shortcut')) {
  shortcut.hidden = false;
  shortcut.onclick = () => {
    showPage(notes.indexOf(document.getElementById(shortcut.getAttribute('aria-controls'))));
    openNote(true);
  };
}

page.querySelector('#prev').onclick = () => turn(-1);
page.querySelector('#next').onclick = () => turn(1);
page.onkeydown = event => {
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    event.preventDefault();
    const control = page.querySelector(event.key === 'ArrowRight' ? '#next' : '#prev');
    control.focus({preventScroll: true});
    control.click();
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
