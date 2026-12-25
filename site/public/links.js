// The saved pages on the home page: choose a collection, open a page, tilt the lot.
// Each collection has a sky of its own, and All goes slowly through the four.
const spill = document.querySelector('.spill');
const cards = spill.querySelector('.cards');
const pills = document.querySelector('.collections');
const nudge = spill.querySelector('.nudge');
let opened;

const section = document.querySelector('.keep');
const skies = {Cooking: 'ember', Design: 'night', Walking: 'morning'};
const round = ['evening', ...Object.values(skies)];
let chosen;

pills.onclick = event => {
  const pill = event.target.closest('button');
  if (!pill) return;
  if (opened) close();
  for (const other of pills.children) other.setAttribute('aria-pressed', other === pill);
  const {collection} = pill.dataset;
  chosen = collection;
  section.dataset.sky = skies[collection] || 'evening';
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
setInterval(() => {
  if (chosen || opened || still.matches || document.hidden || 'away' in section.dataset) return;
  section.dataset.sky = round[(round.indexOf(section.dataset.sky) + 1) % round.length];
}, 9000);
// Nothing moves while it is out of sight.
new IntersectionObserver(([entry]) => section.toggleAttribute('data-away', !entry.isIntersecting)).observe(section);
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
