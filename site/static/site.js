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
  book.classList.toggle('open', open);
  cover.setAttribute('aria-expanded', open);
  cover.setAttribute('aria-label', open ? 'Close sample note' : 'Open sample note');
  page.inert = !open;
  (open ? page.querySelector('input') : cover).focus({preventScroll: true});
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
  button.setAttribute('aria-pressed', button.matches(':first-child'));
  button.onclick = () => {
    for (const colour of colours) colour.setAttribute('aria-pressed', button === colour);
    book.style.setProperty('--cloth', getComputedStyle(button).getPropertyValue('--cloth'));
    if (!reduced.matches) {
      book.animate([{translate: '0 0'}, {translate: '0 -4%', rotate: '-4deg'}, {translate: '0 0'}],
        {duration: 520, easing: 'ease-in-out'});
    }
  };
}
for (const control of document.querySelectorAll('[hidden]')) control.hidden = false;
