// The saved pages on the home page: choose a collection, open a page, tilt the lot.
const spill = document.querySelector('.spill');
const cards = spill.querySelector('.cards');
const pills = document.querySelector('.collections');
const nudge = spill.querySelector('.nudge');
let opened;

pills.onclick = event => {
  const pill = event.target.closest('button');
  if (!pill) return;
  if (opened) close();
  for (const other of pills.children) other.setAttribute('aria-pressed', other === pill);
  const {collection} = pill.dataset;
  // The others stay where they are, further back.
  for (const card of cards.children) card.inert = Boolean(collection) && card.dataset.collection !== collection;
};

for (const card of cards.querySelectorAll('.card')) {
  card.disabled = false;
  card.onclick = () => {
    opened = {card, page: document.getElementById(card.getAttribute('aria-controls'))};
    opened.page.hidden = false;
    cards.inert = true;
    opened.page.focus({preventScroll: true});
  };
}

function close(focus) {
  opened.page.hidden = true;
  cards.inert = false;
  if (focus) opened.card.focus({preventScroll: true});
  opened = undefined;
}
for (const back of spill.querySelectorAll('.back')) back.onclick = () => close(true);
spill.onkeydown = event => {
  if (event.key === 'Escape' && opened) close(true);
};

const still = matchMedia('(prefers-reduced-motion: reduce)');
spill.onpointermove = event => {
  if (event.pointerType !== 'mouse' || still.matches) return;
  const box = spill.getBoundingClientRect();
  cards.style.setProperty('--x', (0.5 - (event.clientY - box.top) / box.height) * 14 + 'deg');
  cards.style.setProperty('--y', ((event.clientX - box.left) / box.width - 0.5) * 18 + 'deg');
};
spill.onpointerleave = () => {
  cards.style.removeProperty('--x');
  cards.style.removeProperty('--y');
};
pills.hidden = nudge.hidden = false;
