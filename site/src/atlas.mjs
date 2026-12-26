// The map on the Explore page of the notebook. The ground is worked out as the app does it
// in crates/core/src/terrain.rs: each note is a hill, and the contour lines go round them.
export const width = 380, height = 250;

// The places are parts of the map in a hundred. site/public/style.css has them too, for the
// names: the security policy leaves no way to give them here. A test compares the two.
export const notes = [
  {id: 'cache', title: 'Cache', folder: 'service', at: [16, 20]},
  {id: 'api', title: 'Search API', folder: 'service', at: [46, 37]},
  {id: 'metrics', title: 'Metrics', folder: 'telemetry', at: [80, 18]},
  {id: 'traces', title: 'Traces', folder: 'telemetry', at: [85, 63]},
  {id: 'tests', title: 'Tests', folder: 'plans', at: [14, 63]},
  {id: 'release', title: 'Release', folder: 'plans', at: [47, 79]},
];
export const links = [['release', 'api'], ['release', 'tests'], ['api', 'cache'], ['api', 'metrics'],
  ['tests', 'cache'], ['metrics', 'traces'], ['api', 'traces']];

const inks = {service: [0, 121, 231], telemetry: [120, 52, 234], plans: [238, 82, 111]};
export const point = note => [note.at[0] / 100 * width, note.at[1] / 100 * height];
const count = id => links.flat().filter(name => name === id).length;
const hills = notes.map(note => ({at: point(note), tall: 1 + count(note.id) * .42, ink: inks[note.folder]}));

const step = 5, wide = 33, meet = 2.4;
const columns = Math.ceil(width / step) + 13, rows = Math.ceil(height / step) + 13;
// The ground goes past the edges, which the lines sway over.
const place = (column, row) => [(column - 6) * step, (row - 6) * step];
const slope = ({at, tall}, [x, y]) => tall * Math.exp(-((x - at[0]) ** 2 + (y - at[1]) ** 2) / (2 * wide * wide));
const ground = (at) => hills.reduce((sum, hill) => sum + slope(hill, at) ** meet, 0) ** (1 / meet);
const heights = Array.from({length: rows}, (_, row) => Array.from({length: columns}, (_, column) => ground(place(column, row))));

function trace(level) {
  const links = new Map();
  const join = (a, b) => { for (const [from, to] of [[a, b], [b, a]]) links.set(from, [...(links.get(from) ?? []), to]); };
  for (let row = 0; row < rows - 1; row++) for (let column = 0; column < columns - 1; column++) {
    const above = [heights[row][column], heights[row][column + 1], heights[row + 1][column + 1], heights[row + 1][column]].map(h => h > level);
    const sides = [`r${column},${row}`, `d${column + 1},${row}`, `r${column},${row + 1}`, `d${column},${row}`];
    const crossed = sides.filter((_, i) => above[i] !== above[(i + 1) % 4]);
    if (crossed.length === 2) join(...crossed);
    if (crossed.length === 4) { join(sides[0], sides[above[0] ? 1 : 3]); join(sides[2], sides[above[0] ? 3 : 1]); }
  }
  const at = key => {
    const [column, row] = key.slice(1).split(',').map(Number);
    const next = key[0] === 'r' ? [column + 1, row] : [column, row + 1];
    const a = heights[row][column], b = heights[next[1]][next[0]], part = (level - a) / (b - a);
    const [from, to] = [place(column, row), place(...next)];
    return from.map((value, i) => value + (to[i] - value) * part);
  };
  const lines = [];
  // The lines that run off the ground first, from one of their ends.
  for (const open of [true, false]) for (const start of links.keys()) {
    if (!links.has(start) || (open && links.get(start).length > 1)) continue;
    const points = [];
    for (let now = start; now; ) {
      points.push(at(now));
      const ways = links.get(now);
      links.delete(now);
      now = ways.find(way => links.has(way));
    }
    lines.push({points, closed: !open});
  }
  // A ring that is hidden by the dot of its note, or nearly, is left out.
  return lines.filter(({points, closed}) => {
    const middle = [0, 1].map(n => points.reduce((sum, at) => sum + at[n], 0) / points.length);
    return !closed || Math.max(...points.map(at => Math.hypot(at[0] - middle[0], at[1] - middle[1]))) > 13;
  });
}

// Fewer points, evenly apart, so that a ring is round all the way.
function paced({points, closed}, pace = 13) {
  const along = closed ? [...points, points[0]] : points;
  const long = along.slice(1).map((to, i) => Math.hypot(to[0] - along[i][0], to[1] - along[i][1]));
  const length = long.reduce((a, b) => a + b, 0), parts = Math.max(closed ? 8 : 2, Math.round(length / pace));
  const kept = [];
  let gone = 0;
  long.forEach((far, i) => {
    while (kept.length < parts && gone + far >= length / parts * kept.length) {
      const part = far ? (length / parts * kept.length - gone) / far : 0;
      kept.push(along[i].map((value, n) => value + (along[i + 1][n] - value) * part));
    }
    gone += far;
  });
  return closed ? kept : [...kept, points.at(-1)];
}

// A line is the colour of the folder it is in, and a mix of the two between them.
function ink(at) {
  const parts = hills.map(hill => slope(hill, at) ** 1.5), all = parts.reduce((a, b) => a + b, 0) || 1;
  const mixed = [0, 1, 2].map(n => hills.reduce((sum, hill, i) => sum + hill.ink[n] * parts[i], 0) / all);
  return '#' + mixed.map(part => Math.min(255, Math.round(part / 24) * 24).toString(16).padStart(2, '0')).join('');
}

function drawn(line) {
  const points = paced(line), n = points.length, middle = (a, b) => a.map((value, i) => (value + b[i]) / 2);
  const write = at => at.map(value => +value.toFixed(1)).join(' ');
  const pieces = line.closed
    ? points.map((at, i) => [middle(points.at(i - 1), at), at, middle(at, points[(i + 1) % n])])
    : points.slice(1, -1).map((at, i) => [middle(points[i], at), at, middle(at, points[i + 2])]);
  const strips = [];
  for (const [from, bend, to] of pieces) {
    const colour = ink(bend);
    if (strips.at(-1)?.colour !== colour) strips.push({colour, d: `M${write(from)}`});
    strips.at(-1).d += `Q${write(bend)} ${write(to)}`;
  }
  return strips;
}

export const levels = Array.from({length: 8}, (_, i) => {
  const paths = new Map();
  for (const line of trace(.3 * 1.36 ** i)) for (const {colour, d} of drawn(line)) paths.set(colour, (paths.get(colour) ?? '') + d);
  return {opacity: +(.2 + .07 * i).toFixed(2), paths: [...paths].map(([colour, d]) => ({colour, d}))};
}).filter(level => level.paths.length);

// The line between two notes bends a little, as in the app.
export function bowed([from, to]) {
  const [a, b] = [from, to].map(id => point(notes.find(note => note.id === id)));
  const bend = [(a[0] + b[0]) / 2 - (b[1] - a[1]) * .12, (a[1] + b[1]) / 2 + (b[0] - a[0]) * .12];
  return `M${a}Q${bend.map(value => +value.toFixed(1))} ${b}`;
}
