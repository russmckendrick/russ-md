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
const notebook = document.querySelector('#notebook');
const shortcuts = [...notebook.querySelectorAll('.example-pages button')];
const notes = shortcuts.map(button => document.getElementById(button.getAttribute('aria-controls')));
let current = 0;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const compact = matchMedia('(max-width: 860px)');
const settle = 'cubic-bezier(.2,.82,.25,1)';
const studio = notebook.querySelector('.studio');
const stage = notebook.parentElement;
let swing;

// Measure the cover before changing the grid. The spine is the midpoint
// of its left edge, including the tilt under the pointer.
function measureCover() {
  const rect = cover.getBoundingClientRect();
  const matrix = new DOMMatrix(getComputedStyle(book).transform);
  const width = cover.offsetWidth;
  return {
    x:rect.left + rect.width / 2 - matrix.a * width / 2,
    y:rect.top + rect.height / 2 - matrix.b * width / 2,
    width, height:cover.offsetHeight, matrix
  };
}

function hinge(open, before) {
  swing?.cancel();
  if (reduced.matches) return;
  if (compact.matches) {
    swing = notebook.animate([{opacity:.25, translate:'0 10px'}, {opacity:1, translate:'0 0'}],
      {duration:320, easing:settle});
    return;
  }
  const closed = open ? before : measureCover();
  const spread = open ? studio.getBoundingClientRect() : before;
  const bounds = stage.getBoundingClientRect();
  const binding = document.createElement('div');
  binding.className = 'binding';
  binding.inert = true;
  const front = document.createElement('div');
  front.className = 'book';
  const face = document.createElement('div');
  face.className = 'cover';
  face.append(cover.querySelector('svg').cloneNode(true));
  front.append(face);
  const back = document.createElement('div');
  back.className = 'lining';
  binding.append(front, back);
  Object.assign(binding.style, {
    left:(spread.left - bounds.left) + 'px', top:(spread.top - bounds.top) + 'px',
    width:spread.width + 'px', height:spread.height + 'px'
  });
  binding.style.setProperty('--cloth', getComputedStyle(notebook).getPropertyValue('--cloth'));
  stage.append(binding);

  const dx = closed.x - spread.left;
  const dy = closed.y - spread.top - spread.height / 2;
  const start = `translate(${dx}px,${dy}px) ${closed.matrix} scale(${closed.width/spread.width},${closed.height/spread.height})`;
  const duration = open ? 780 : 580;
  const timing = {duration, direction:open ? 'normal' : 'reverse'};
  // Separate the change in size from the turn so the rotation never
  // interpolates through a flattened perspective matrix.
  swing = binding.animate([
    {transform:start}, {transform:'none', offset:.7}, {transform:'none'}
  ], {...timing, easing:settle});
  // Stop the printed side edge-on. Even a browser that composites SVG
  // descendants separately can never draw the lettering backwards.
  const edge = .42;
  const faceTiming = {...timing, fill:'both'};
  front.animate([
    {transform:'perspective(2200px) rotateY(0deg)', easing:'cubic-bezier(.42,0,.68,.42)'},
    {transform:'perspective(2200px) rotateY(-90deg)', offset:edge},
    {transform:'perspective(2200px) rotateY(-90deg)'}
  ], faceTiming);
  back.animate([
    {transform:'perspective(2200px) rotateY(90deg) translateX(-100%)'},
    {transform:'perspective(2200px) rotateY(90deg) translateX(-100%)', offset:edge,
      easing:'cubic-bezier(.21,.53,.3,1)'},
    {transform:'perspective(2200px) rotateY(0deg) translateX(-100%)'}
  ], faceTiming);
  front.animate([{opacity:1}, {opacity:1, offset:edge-.015}, {opacity:0, offset:edge}, {opacity:0}], faceTiming);
  back.animate([{opacity:0}, {opacity:0, offset:edge}, {opacity:1, offset:edge+.015},
    {opacity:1, offset:.65}, {opacity:0}], faceTiming);
  const reveal = notebook.animate([{opacity:0}, {opacity:1}], {
    duration:duration * .42, delay:open ? 0 : duration * .58, fill:'backwards', easing:settle
  });
  const copy = open && notebook.firstElementChild.animate([{opacity:0}, {opacity:1}],
    {duration:260, delay:duration * .61, easing:settle, fill:'backwards'});
  swing.onfinish = swing.oncancel = () => {
    if (copy) copy.cancel();
    binding.remove();
    reveal.cancel();
  };
}

function showPage(index, turn = true) {
  const previous = current;
  current = (index + notes.length) % notes.length;
  notes.forEach((note, i) => {
    note.hidden = i !== current;
    shortcuts[i].setAttribute('aria-pressed', i === current && !page.inert);
  });
  if (!turn || previous !== current) page.querySelector('.notes').scrollTop = 0;
  if (turn && previous !== current && !reduced.matches) {
    const direction = index > previous ? 1 : -1;
    const leaf = page.querySelector('.notes');
    leaf.getAnimations().forEach(animation => animation.cancel());
    leaf.animate([
      {opacity:.15, transform:`perspective(1200px) translateX(${direction*22}px) rotateY(${direction*18}deg)`},
      {opacity:1, transform:'none'}
    ], {duration:430, easing:settle});
  }
  const title = notes[current].querySelector('strong').textContent;
  page.querySelector('.filename').textContent = title + '.md';
  page.querySelector('.turn span').textContent = (current + 1) + ' / ' + notes.length;
}

function openNote(open, index = 0) {
  const changing = page.inert === open;
  const before = changing && (open ? measureCover() : studio.getBoundingClientRect());
  notebook.classList.toggle('reading-book', open);
  book.classList.toggle('open', open);
  if (changing) book.getAnimations().forEach(animation => animation.cancel());
  cover.setAttribute('aria-expanded', open);
  page.inert = !open;
  showPage(index, !changing);
  if (changing) hinge(open, before);
  (open ? notes[current] : cover).focus({preventScroll:true});
  if (compact.matches) {
    (open ? page : notebook).scrollIntoView({block:'nearest'});
  }
}
cover.disabled = false;
cover.onclick = () => openNote(true);
document.querySelector('.hint').onclick = cover.onclick;
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && !page.inert) openNote(false);
});

const scene = document.querySelector('.scene');
scene.onpointermove = event => {
  if (!page.inert || event.pointerType !== 'mouse' || reduced.matches) return;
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
    notebook.style.setProperty('--cloth', getComputedStyle(button).getPropertyValue('--cloth'));
    if (page.inert && !reduced.matches) {
      book.animate([{translate: '0 0'}, {translate: '0 -4%', rotate: '-4deg'}, {translate: '0 0'}],
        {duration: 520, easing: 'ease-in-out'});
    }
  };
}
for (const control of [copy, document.querySelector('.hint'), document.querySelector('.palette')]) control.hidden = false;

notebook.querySelector('.example-pages').hidden = false;
shortcuts.forEach((button, i) => button.onclick = () => openNote(true, i));
page.querySelector('.prev').onclick = () => showPage(current - 1);
page.querySelector('.next').onclick = () => showPage(current + 1);
page.querySelector('.close').onclick = () => openNote(false);

page.onkeydown = event => {
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    event.preventDefault();
    showPage(current + (event.key === 'ArrowRight' ? 1 : -1));
    notes[current].focus({preventScroll:true});
  }
};

// The Mermaid and Markdown pages each show what they are written as.
for (const source of page.querySelectorAll('.source')) {
  const text = page.querySelector('#' + source.getAttribute('aria-controls'));
  source.onclick = () => {
    text.hidden = !text.hidden;
    source.nextElementSibling.hidden = !text.hidden;
    source.setAttribute('aria-expanded', !text.hidden);
    if (!reduced.matches) (text.hidden ? source.nextElementSibling : text).animate(
      [{opacity:.2, translate:'0 6px'}, {opacity:1, translate:'0 0'}], {duration:280, easing:settle});
    source.textContent = text.hidden ? 'Show source' : 'Show ' + source.dataset.shown;
  };
}

// Keep the expanded instructions in view without scrolling the website.
for (const section of page.querySelectorAll('#ai details')) {
  section.ontoggle = () => {
    if (!section.open || page.inert || section.closest('article').hidden) return;
    const pane = page.querySelector('.notes');
    const bounds = pane.getBoundingClientRect();
    const rect = section.getBoundingClientRect();
    const delta = Math.min(rect.top - bounds.top - 8, Math.max(0, rect.bottom - bounds.bottom + 8));
    pane.scrollBy({top:delta, behavior:reduced.matches ? 'instant' : 'smooth'});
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

// Explore: choosing a note brings it and those it is linked to nearer, fades the others and
// says what the links are. Choosing it again, or the ground, shows the whole map.
const map = page.querySelector('.map');
const dots = Array.from(map.querySelectorAll('button'));
const lines = Array.from(map.querySelectorAll('.link'));
const veils = Array.from(map.querySelectorAll('.veil'));
const hint = page.querySelector('#links').textContent;
const list = new Intl.ListFormat('en-GB');
function explore(name) {
  const titles = names => list.format(names.map(name => dots.find(d => d.dataset.note === name).textContent));
  const to = lines.filter(l => l.dataset.from === name).map(l => l.dataset.to);
  const from = lines.filter(l => l.dataset.to === name).map(l => l.dataset.from);
  const near = note => !name || [name, ...to, ...from].includes(note.dataset.note);
  for (const dot of dots) {
    dot.setAttribute('aria-pressed', dot.dataset.note === name);
    dot.classList.toggle('away', !near(dot));
  }
  for (const veil of veils) veil.classList.toggle('on', !near(veil));
  for (const line of lines) line.classList.toggle('on', [line.dataset.from, line.dataset.to].includes(name));

  // The nearest view that has them all in it, in hundredths of the map.
  const [left, top] = ['--left', '--top'].map(side => dots.filter(near).map(dot => +getComputedStyle(dot).getPropertyValue(side)));
  const [across, down] = [left, top].map(all => [Math.min(...all), Math.max(...all)]);
  const zoom = name ? Math.max(1, Math.min(1.7, 64 / (across[1] - across[0]), 70 / (down[1] - down[0]))) : 1;
  const start = ([least, most]) => Math.min(0, Math.max(100 - 100 * zoom, 50 - zoom * (least + most) / 2));
  map.style.setProperty('--zoom', zoom);
  map.style.setProperty('--x', start(across));
  map.style.setProperty('--y', start(down));

  page.querySelector('#links').textContent = name ? [
    to.length && 'Links to ' + titles(to) + '.',
    from.length && titles(from) + (from.length > 1 ? ' link here.' : ' links here.'),
  ].filter(Boolean).join(' ') : hint;
}
map.onclick = ({target}) => {
  const dot = target.closest('button');
  explore(dot?.getAttribute('aria-pressed') === 'false' ? dot.dataset.note : undefined);
};

// Keep the enlarged image and the preview in the same appearance as the page.
const switcher = document.querySelector('.switcher');
const previews = switcher.querySelectorAll('button');
const systemDark = matchMedia('(prefers-color-scheme: dark)');
function syncPreview() {
  const theme = document.documentElement.dataset.theme;
  const dark = theme === 'dark' || (theme === 'system' && systemDark.matches);
  for (const source of document.querySelectorAll('.pier source')) {
    source.media = dark ? 'all' : 'not all';
  }
  for (const preview of document.querySelectorAll('.window')) {
    const source = preview.querySelector('source');
    source.media = dark ? 'all' : 'not all';
    if (preview.matches('a') && !preview.closest('.tour')) preview.href = dark ? source.srcset : preview.querySelector('img').src;
  }
  showTour(dark);
  showFilm(dark);
}

// The tour of the app, over a still of its first frame. It plays while it is on screen in a
// tab that is in front, and is not fetched before that. With Reduce Motion it waits for the
// button.
const video = document.querySelector('.film video');
const playFilm = document.querySelector('#view-tour button');
let filming = !reduced.matches;
let inView = false;
function showFilm(dark) {
  const film = `/images/app-tour-${dark ? 'dark' : 'light'}.mp4`;
  playFilm.textContent = filming ? 'Stop the tour' : 'Play the tour';
  if (!inView || !filming || document.hidden) {
    video.pause();
    return;
  }
  if (video.getAttribute('src') !== film) {
    // The still of the other appearance until this one has something to show.
    video.hidden = true;
    video.src = film;
  }
  video.play().catch(error => {
    // Stopped before it began, by the button or by going off screen, is not a refusal.
    if (error.name === 'AbortError') return;
    filming = false;
    playFilm.textContent = 'Play the tour';
  });
}
video.onplaying = () => video.hidden = false;
playFilm.onclick = () => {
  filming = !filming;
  syncPreview();
};
playFilm.hidden = false;
document.addEventListener('visibilitychange', syncPreview);
new IntersectionObserver(entries => {
  inView = entries.at(-1).isIntersecting;
  syncPreview();
}, {threshold: .3}).observe(video.parentElement);

// The tour of the terminal version. It is a still until the window is on screen, so that it
// begins at the beginning, and again when it is stopped. With Reduce Motion it stays one.
const tour = document.querySelector('.tour');
const playTour = tour.querySelector('button');
let touring = false;
function showTour(dark) {
  const mode = dark ? 'dark' : 'light';
  tour.querySelector('a').href = `/images/terminal-tour-${mode}.svg`;
  const picture = name => touring ? `/images/terminal-tour-${name}.svg` : `/images/terminal-${name}.png`;
  tour.querySelector('source').srcset = picture('dark');
  tour.querySelector('img').src = picture('light');
  playTour.textContent = touring ? 'Stop the tour' : 'Play the tour';
}
function setTour(on) {
  touring = on;
  syncPreview();
}
new MutationObserver(syncPreview).observe(document.documentElement, {attributeFilter:['data-theme']});
systemDark.addEventListener('change', syncPreview);
syncPreview();
const watchTour = new IntersectionObserver(entries => {
  if (!entries.some(entry => entry.isIntersecting)) return;
  watchTour.disconnect();
  setTour(true);
}, {threshold: .6});
playTour.onclick = () => {
  watchTour.disconnect();
  setTour(!touring);
};
if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
  playTour.hidden = false;
  watchTour.observe(tour.querySelector('a'));
}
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
