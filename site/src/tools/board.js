// A diagram that is edited where it is drawn, as it is in the app's inline style. What is in the
// diagram, where it is and what each change does to the text come from the engine. Here are the
// selection, the bar, the field and the lines.
const NS = 'http://www.w3.org/2000/svg';
const icons = {
  add: 'M8 3v10M3 8h10', remove: 'M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M6.8 7v3.5M9.2 7v3.5',
  undo: 'M5.5 3 2.5 6l3 3M3 6h6.5a3.5 3.5 0 0 1 0 7H6', redo: 'm10.5 3 3 3-3 3M13 6H6.5a3.5 3.5 0 0 0 0 7H10',
  up: 'M8 13V3M4.5 6.5 8 3l3.5 3.5', down: 'M8 3v10M4.5 9.5 8 13l3.5-3.5', open: 'm5 6.5 3 3 3-3',
};
// How far the pointer goes before a line follows it, and how big a handle is across, on the screen.
const PULL = 5, HANDLE = 7;

const make = (name, properties, ...children) => {
  const element = Object.assign(document.createElement(name), properties);
  element.append(...children);
  return element;
};
const draw = (name, attributes) => {
  const element = document.createElementNS(NS, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
};
const icon = name => {
  const svg = draw('svg', { class: 'ic', viewBox: '0 0 16 16', 'aria-hidden': 'true' });
  svg.append(draw('path', { d: icons[name] }));
  return svg;
};
const key = part => part ? JSON.stringify(part) : '';
/** The name of a box in the source, which is what a line is drawn between. */
const end = part => part?.node ?? part?.group;

/**
 * `ask` gives the engine once it has loaded. `write` puts a changed diagram's text back.
 * `history` has `undo` and `redo`, and says which there are.
 */
export function board({ bar, ask, write, history }) {
  const image = make('img', { draggable: false, alt: '' });
  const marks = draw('svg', { 'aria-hidden': 'true' });
  const said = make('span', { className: 'unseen' });
  said.setAttribute('aria-live', 'polite');
  const element = make('div', { className: 'board', tabIndex: 0 }, image, marks, said);
  element.setAttribute('role', 'application');

  let open, pieces = new Map(), selected = '', hover = '', wire, field, problem = '', told = '', why = '';

  const piece = () => pieces.get(selected);
  const scale = () => marks.getBoundingClientRect().width / open.width || 1;
  const place = event => {
    const at = marks.getBoundingClientRect();
    return { x: (event.clientX - at.left) / scale(), y: (event.clientY - at.top) / scale() };
  };
  const found = question => { try { return key(ask()(question).part); } catch { return ''; } };
  const sides = ({ x, y, width, height }, out = 0) => [[x + width / 2, y - out], [x + width + out, y + height / 2], [x + width / 2, y + height + out], [x - out, y + height / 2]];

  function described() {
    const name = open?.sketch?.name ?? 'Diagram', part = piece();
    if (!part) return name;
    const words = part.label.replace(/\n/g, ' ');
    if (!part.ends) return `${name}: ${words}`;
    return words ? `${name}: ${words}, from ${part.ends[0]} to ${part.ends[1]}` : `${name}: line from ${part.ends[0]} to ${part.ends[1]}`;
  }

  /* What is drawn over the drawing. Its sizes are the screen's, whatever the drawing's scale. */

  function paint() {
    const one = 1 / scale(), shown = [];
    const mark = (name, kind, width) => {
      const part = pieces.get(name);
      if (!part) return;
      for (const { x, y, width: w, height: h } of [...part.boxes, ...part.words ? [part.words] : []]) {
        shown.push(draw('rect', { class: kind, x: x - 3 * one, y: y - 3 * one, width: w + 6 * one, height: h + 6 * one, rx: 6 * one, 'stroke-width': width * one }));
      }
      if (part.path.length < 2) return;
      const line = draw('path', { class: kind, d: 'M' + part.path.map(at => at.join(' ')).join('L'), 'stroke-width': (width + .5) * one });
      if (part.words) {
        // The line goes round its words, not through them.
        const { x, y, width: w, height: h } = part.words, clip = draw('clipPath', { id: 'round-' + kind });
        clip.append(draw('path', { 'clip-rule': 'evenodd', d: `M-999-999H${open.width + 999}V${open.height + 999}H-999ZM${x - 3 * one} ${y - 3 * one}h${w + 6 * one}v${h + 6 * one}h${-w - 6 * one}Z` }));
        shown.push(clip);
        line.setAttribute('clip-path', `url(#round-${kind})`);
      }
      shown.push(line);
    };
    const over = wire?.drawn ? wire.to : hover;
    if (over !== selected) mark(over, 'over', 1.5);
    mark(selected, 'chosen', 2);
    const part = piece();
    if (wire?.drawn) {
      const { x, y, width, height } = pieces.get(wire.from).boxes[0];
      shown.push(draw('path', { class: 'chosen', d: `M${x + width / 2} ${y + height / 2}L${wire.x} ${wire.y}`, 'stroke-width': 1.5 * one }));
    } else if (part?.joins && part.boxes[0] && !field) {
      const box = part.boxes[0], out = 3 * one;
      // A finger that starts here draws a line. Anywhere else it scrolls.
      shown.push(draw('rect', { class: 'grab', x: box.x - 3 * out, y: box.y - 3 * out, width: box.width + 6 * out, height: box.height + 6 * out }));
      for (const [cx, cy] of sides(box, out)) shown.push(draw('circle', { class: 'handle', cx, cy, r: HANDLE / 2 * one, 'stroke-width': 1.5 * one }));
    }
    marks.replaceChildren(...shown);
    marks.style.cursor = hover ? 'pointer' : '';
    const now = described();
    if (now === told) return;
    told = said.textContent = now;
    element.setAttribute('aria-label', now);
  }

  function select(name) {
    problem = '';
    selected = name;
    refresh();
  }
  function refresh() { paint(); fill(); }

  /* The bar */

  let menu;
  function shut(back) {
    if (!menu) return;
    const { list, button } = menu;
    menu = undefined;
    list.remove();
    button.setAttribute('aria-expanded', 'false');
    if (back) button.focus();
  }
  function drop(button, entries, pick) {
    const again = menu?.button === button;
    shut();
    if (again) return;
    const list = make('div', { className: 'drop-list' }, ...entries.map(({ key: id, name, on }) => {
      const item = make('button', { type: 'button', textContent: name });
      item.setAttribute('role', on === undefined ? 'menuitem' : 'menuitemradio');
      if (on !== undefined) item.setAttribute('aria-checked', on);
      item.addEventListener('click', () => { shut(); element.focus({ preventScroll: true }); pick(id); });
      return item;
    }));
    list.setAttribute('role', 'menu');
    list.addEventListener('keydown', event => {
      const items = Array.from(list.children), at = items.indexOf(document.activeElement);
      const next = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[event.key];
      if (next !== undefined) items.at(next % items.length).focus();
      else if (event.key === 'Escape') shut(true);
      else if (event.key === 'Tab') return shut(true);
      else return;
      event.preventDefault();
    });
    document.body.append(list);
    const at = button.getBoundingClientRect();
    list.style.left = `${Math.max(8, Math.min(at.left, innerWidth - list.offsetWidth - 8))}px`;
    list.style.top = `${at.bottom + 6}px`;
    list.style.maxHeight = `${innerHeight - at.bottom - 18}px`;
    button.setAttribute('aria-expanded', 'true');
    menu = { list, button };
    (list.querySelector('[aria-checked=true]') ?? list.firstChild).focus({ preventScroll: true });
  }
  addEventListener('pointerdown', event => { if (menu && !menu.list.contains(event.target) && !menu.button.contains(event.target)) shut(); }, true);
  for (const name of ['resize', 'scroll']) addEventListener(name, event => { if (menu && event.target !== menu.list) shut(); }, true);

  // Pressing a button must not take the keyboard from the field before what is in it is kept.
  bar.addEventListener('pointerdown', event => { if (event.target.closest('button')) event.preventDefault(); });
  bar.addEventListener('mousedown', event => { if (event.target.closest('button')) event.preventDefault(); });

  function fill() {
    shut();
    const parts = [], part = piece(), sketch = open?.sketch;
    const button = (label, act, title, opens) => {
      const made = make('button', { type: 'button', title: title ?? '' }, ...label);
      if (title) made.setAttribute('aria-label', title);
      if (opens) { made.setAttribute('aria-haspopup', 'menu'); made.setAttribute('aria-expanded', 'false'); }
      made.addEventListener('click', () => {
        // Keeping what was being written makes the bar again, and this button with it.
        if (field) { const at = Array.from(bar.children).indexOf(made); if (keep()) return bar.children[at]?.click(); }
        act(made);
        if (!opens && !field) element.focus({ preventScroll: true });
      });
      parts.push(made);
      return made;
    };
    const gap = () => parts.push(document.createElement('i'));
    if (sketch) {
      const { additions, choices } = part ?? sketch;
      if (additions.length) button([icon('add'), 'Add', icon('open')], made => drop(made, additions, add), undefined, true);
      for (const { title, chosen, options } of choices) {
        const now = options.find(option => option.key === chosen)?.name;
        button([now ? `${title}: ${now}` : title, icon('open')], made => drop(made, options.map(option => ({ ...option, on: option.key === chosen })), id => change({ choose: { part: part?.part ?? null, key: id } })), undefined, true);
      }
      if (part) {
        if (part.label || part.ends) button(['Words'], () => openField(false), 'Edit the words on it');
        if (part.details !== null) button([sketch.details], () => openField(true));
        if (part.reverses) button(['Reverse'], () => change({ reverse: { part: part.part } }));
        if (part.moves) {
          button([icon('up')], () => change({ move: { part: part.part, later: false } }), 'Move before the one above');
          button([icon('down')], () => change({ move: { part: part.part, later: true } }), 'Move after the one below');
        }
        button([icon('remove')], remove, 'Remove from the diagram');
      }
    }
    const words = problem || (sketch ? part ? '' : 'Click a part to change it' : why);
    if (words) { if (sketch) gap(); parts.push(make('span', { textContent: words })); }
    parts.push(make('b', {}));
    const { undo, redo } = history();
    button([icon('undo')], () => undo(), 'Undo').disabled = !undo;
    button([icon('redo')], () => redo(), 'Redo').disabled = !redo;
    bar.replaceChildren(...parts);
  }

  /* Changing it */

  function change(edit) {
    let made;
    try { made = ask()({ do: 'edit', edit }); } catch { /* it is refused */ }
    if (!made?.source) {
      problem = 'Mermaid cannot draw that';
      refresh();
      return false;
    }
    problem = '';
    hover = '';
    selected = key(made.select);
    write(made.source);
    return true;
  }
  function add(id) {
    if (change({ add: { key: id, beside: piece()?.part ?? null } }) && piece()?.label) openField(false);
  }
  function remove() { if (piece()) change({ remove: { part: piece().part } }); }

  function openField(details, typed) {
    const part = piece();
    if (!part?.anchor) return;
    const was = details ? part.details : part.label, by = scale(), at = part.anchor;
    const input = make('textarea', { value: typed ?? was, rows: details ? 3 : 1, spellcheck: false, className: details ? 'words lines' : 'words' });
    input.setAttribute('aria-label', details ? open.sketch.details : 'Words');
    const width = Math.min(420, Math.max(at.width * by + 12, details ? 260 : 150));
    input.style.width = `${width}px`;
    // It stays on the sheet, for a part at the drawing's edge.
    const pane = element.closest('.page'), left = element.getBoundingClientRect().left - pane.getBoundingClientRect().left + pane.scrollLeft;
    input.style.left = `${Math.max(8 - left, Math.min((at.x + at.width / 2) * by - width / 2, pane.scrollLeft + pane.clientWidth - left - width - 8))}px`;
    input.style.top = `${(at.y + at.height / 2) * by - 18}px`;
    const grow = () => { input.style.height = 'auto'; input.style.height = `${input.scrollHeight + 2}px`; };
    input.addEventListener('input', grow);
    input.addEventListener('blur', () => keep());
    input.addEventListener('keydown', event => {
      event.stopPropagation();
      if (event.isComposing) return;
      const done = event.key === 'Tab' || event.key === 'Enter' && (event.metaKey || event.ctrlKey || !details && !event.shiftKey);
      if (event.key === 'Escape') field = undefined;
      else if (!done) return;
      event.preventDefault();
      if (field) keep(); else { input.remove(); refresh(); }
      element.focus({ preventScroll: true });
    });
    wire = undefined;
    problem = '';
    field = { part: part.part, details, was, input };
    element.append(input);
    grow();
    input.focus({ preventScroll: true });
    if (typed === undefined && !details) input.select(); else input.setSelectionRange(input.value.length, input.value.length);
    refresh();
  }
  /** Writes what is in the field into the diagram. Says whether that changed anything. */
  function keep() {
    if (!field) return false;
    const { part, details, was, input } = field, text = input.value;
    field = undefined;
    input.remove();
    if (text.trim() === was.trim()) { refresh(); return false; }
    return change({ [details ? 'details' : 'label']: { part, text } });
  }

  /* The pointer */

  const onHandle = event => {
    const part = piece();
    if (!part?.joins || !part.boxes[0]) return '';
    const by = scale(), at = marks.getBoundingClientRect();
    return sides(part.boxes[0], 3 / by).some(([x, y]) => Math.hypot(at.left + x * by - event.clientX, at.top + y * by - event.clientY) <= HANDLE + 2) ? selected : '';
  };
  const under = event => onHandle(event) || found({ do: 'at', ...place(event) });
  // The browser counts two clicks as a pair only on the same element, and the marks are made
  // again after the first.
  let last = { time: -1e3 };
  const twice = (event, at) => {
    const before = last;
    last = { time: event.timeStamp, x: event.clientX, y: event.clientY, at };
    const pair = at && at === before.at && event.timeStamp - before.time < 500 && Math.hypot(event.clientX - before.x, event.clientY - before.y) < 8;
    if (pair) last = { time: -1e3 };
    return pair;
  };
  let pair = false;
  marks.addEventListener('pointerdown', event => {
    if (event.button || !open?.sketch) return;
    keep();
    const touch = event.pointerType === 'touch';
    if (touch && !event.target.classList.contains('grab') && !event.target.classList.contains('handle')) return;
    const handle = onHandle(event), at = handle || under(event);
    if (!touch || at) select(at);
    pair = !touch && twice(event, handle ? '' : at);
    if (pieces.get(at)?.joins) {
      wire = { from: at, to: '', began: [event.clientX, event.clientY], drawn: false };
      marks.setPointerCapture(event.pointerId);
    }
  });
  marks.addEventListener('pointermove', event => {
    if (!open?.sketch) return;
    if (!wire) {
      const now = event.pointerType === 'touch' ? '' : under(event);
      if (now !== hover) { hover = now; paint(); }
      return;
    }
    wire.drawn ||= Math.hypot(event.clientX - wire.began[0], event.clientY - wire.began[1]) > PULL;
    if (!wire.drawn) return;
    Object.assign(wire, place(event));
    const to = found({ do: 'box', x: wire.x, y: wire.y });
    wire.to = to === wire.from ? '' : to;
    paint();
  });
  marks.addEventListener('pointerup', () => {
    const { from, to, drawn } = wire ?? {};
    wire = undefined;
    if (pair && !drawn) { pair = false; return openField(false); }
    if (!from) return;
    if (drawn && to) change({ connect: { from: end(pieces.get(from).part), to: end(pieces.get(to).part) } });
    else paint();
  });
  marks.addEventListener('pointercancel', () => { wire = undefined; paint(); });
  marks.addEventListener('pointerleave', () => { if (!wire && hover) { hover = ''; paint(); } });
  // A finger may have been scrolling, so its choice is made when it has come and gone.
  marks.addEventListener('click', event => {
    if (event.pointerType !== 'touch' || !open?.sketch) return;
    const at = under(event);
    select(at);
    if (twice(event, at)) openField(false);
  });

  /* The keys */

  element.addEventListener('keydown', event => {
    if (event.target !== element || event.isComposing || !open?.sketch) return;
    const command = event.metaKey || event.ctrlKey || event.altKey, names = Array.from(pieces.keys());
    const arrow = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
    if (event.key === 'Tab' && !command) {
      // Past the last part, or before the first, the key goes on to the rest of the page.
      const at = selected ? names.indexOf(selected) + (event.shiftKey ? -1 : 1) : event.shiftKey ? -1 : 0;
      const next = names[at] ?? '';
      if (!next) { if (selected) select(''); return; }
      select(next);
    } else if (event.key === 'Escape' && (wire || selected)) {
      wire = undefined;
      select('');
    } else if (!selected || command) return;
    else if (arrow) {
      const next = found({ do: 'towards', part: piece().part, across: arrow[0], down: arrow[1] });
      if (next) select(next);
    } else if (event.key === 'Enter') openField(false);
    else if (event.key === 'Backspace' || event.key === 'Delete') remove();
    else if (event.key.length === 1) openField(false, event.key === ' ' ? undefined : event.key);
    else return;
    event.preventDefault();
    reveal();
  });
  function reveal() {
    const mark = marks.querySelector('.chosen');
    if (mark && !field) mark.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
  new ResizeObserver(() => { if (open) paint(); }).observe(element);

  return {
    element,
    /** Shows a drawing. What was selected still is, if it is there. */
    show(opened, svg) {
      open = opened;
      pieces = new Map((opened.sketch?.parts ?? []).map(part => [key(part.part), part]));
      if (!pieces.has(selected)) selected = '';
      if (field) { const { input } = field; field = undefined; input.remove(); }
      hover = '';
      wire = undefined;
      image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
      image.width = Math.round(opened.width);
      image.height = Math.round(opened.height);
      marks.setAttribute('viewBox', `0 0 ${opened.width} ${opened.height}`);
      element.style.width = `${opened.width}px`;
      element.style.minWidth = `min(${Math.round(opened.width * .7)}px, 100%)`;
      why = 'This one is edited as source';
      refresh();
    },
    /** There is no drawing to edit, and `reason` is what the bar says of it. */
    close(reason) {
      open = undefined;
      pieces = new Map();
      selected = hover = problem = '';
      field = wire = undefined;
      element.querySelector('textarea')?.remove();
      why = reason;
      fill();
    },
    refresh: fill,
  };
}
