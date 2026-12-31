// The linked notes shown in the Explore, note info, history, folder and callout screenshots. The other
// sample notes test the reader and have too few links for a map. These write only where they are told.
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { crc32, deflateSync, gzipSync } from 'node:zlib';

const notes = {
  'Projects/Project kickoff': ['We move the shop to the new platform before the summer. The money is in [[Budget 2027]] and what we agreed to leave out is in [[Scope]].',
    '## People', 'Priya runs the build and Sam has the budget. [[Suppliers]] need a decision by the end of the month.',
    '## This week', '- [x] Agree the [[Scope]] with Sam\n- [x] Book the rehearsal\n- [ ] Send the [[Migration plan]] round',
    '## What could go wrong', 'The worst cases are written down in [[Risks]], with who watches each one. We read them again before the [[Team offsite]].',
    '## Afterwards', 'Write up what we learnt, as [[How teams learn]] suggests.'],
  'Projects/Launch checklist': ['One page, from the [[Migration plan]] and [[The Checklist Manifesto]]. :rocket:',
    '> [!TIP]\n> Read each line aloud, and tick it when someone answers.',
    '- [x] Rehearse the move twice\n- [ ] Tell customers on Thursday',
    '> [!WARNING]\n> Orders stop at 22:00. See [[Risks]] for the way back.',
    '![Running order](../assets/running-order.pdf)'],
  'Projects/Migration plan': ['Two rehearsals, then one quiet Sunday. The runbook borrows its shape from [[The Checklist Manifesto]].', 'Targets are in [[Hosting options]].'],
  'Projects/Risks': ['The date depends on one supplier. If they slip, we fall back to the smaller [[Scope]].', 'The cutover needs the [[Migration plan]].'],
  'Projects/Scope': ['In: catalogue, checkout, accounts. Out: the loyalty scheme, which keeps coming back in [[Customer interviews]].'],
  'Projects/Suppliers': ['Three quotes so far. The cheapest one worries me, and I have said why in [[Risks]].', 'Terms are compared in [[Budget 2027]].'],
  'Work/Budget 2027': ['The first pass came in high. Hosting is the easy saving, see [[Hosting options]].', 'Training is the line to protect, for the reasons in [[How teams learn]].'],
  'Work/Customer interviews': ['Nine calls. People want to find their last order.', 'This changed the [[Scope]] and started [[Search that forgives]].'],
  'Work/Hosting options': ['Two real choices, and the dull one wins. Costs feed [[Budget 2027]].'],
  'Work/Talk outline': ['Open with [[Why paper works]], end with [[Calm software]]. Ten minutes, no slides.'],
  'Work/Team offsite': ['Two days, one question: what do we stop doing? Use the exercise in [[How teams learn]].', 'Show the [[Migration plan]] on day two.'],
  'Ideas/A year of notes': ['What stuck was what I linked. It began with [[Linking your thinking]] and [[Why paper works]].', 'Turn this into a [[Talk outline]].'],
  'Ideas/Calm software': ['Tools that wait to be asked. The best example is still a notebook, as in [[Why paper works]].'],
  'Ideas/Search that forgives': ['Spelling should never be the reason someone finds nothing. Came out of [[Customer interviews]], and is close to [[Calm software]].'],
  'Ideas/Why paper works': ['Paper has edges. You know how much is left. More in [[Linking your thinking]].', 'I want [[Calm software]] to feel like this.'],
  'Reading/How teams learn': ['Practice in small groups beats a day of slides. It pairs with [[The Checklist Manifesto]].'],
  'Reading/Linking your thinking': ['Write one idea to a note, then link it to another. See [[A year of notes]].'],
  'Reading/The Checklist Manifesto': ['Short lists, made by the people who use them. Good for [[How teams learn]].'],
  'Reading/Thinking in Systems': ['Look for the loop before the culprit. Changed how I wrote [[Risks]].'],
  'Inbox/Garden in spring': ['Move the ferns. Ask about the wall.'],
};
const entries = [
  'Talked through [[X]] with Priya.', 'Read over [[X]] on the train.',
  'Spent the morning on [[X]] and got further than I expected.',
  'Came back to [[X]]. It reads better now.', 'A question to add to [[X]]: who is it for?',
];

export const folders = {
  Ideas: { icon: 'lightbulb', colour: 'ochre' },
  Projects: { icon: 'rocket', colour: 'ink-blue', description: 'Work with an end date. Finish with a checklist.' },
  Reading: { icon: 'book-open', colour: 'forest' },
  Work: { icon: 'briefcase', colour: 'plum' },
};

// One page with a heading and a few lines. The offsets have to be right for macOS to read it.
function pdf() {
  const lines = [['22:00', 'Close the shop'], ['22:15', 'Last copy of the orders'], ['23:00', 'Move the address'],
    ['23:30', 'Place a test order'], ['00:00', 'Open again']];
  const text = 'BT /F1 34 Tf 56 330 Td (Running order) Tj ET\n' + lines.map(([time, what], i) =>
    `BT /F1 18 Tf 56 ${270 - i * 44} Td (${time}) Tj /F2 18 Tf 84 0 Td (${what}) Tj ET 0.8 G 56 ${256 - i * 44} m 544 ${256 - i * 44} l S`).join('\n');
  const objects = ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>',
    '<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 400]/Contents 4 0 R/Resources<</Font<</F1 5 0 R/F2 6 0 R>>>>>>',
    `<</Length ${text.length}>>\nstream\n${text}\nendstream`,
    '<</Type/Font/Subtype/Type1/BaseFont/Helvetica-Bold>>', '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>'];
  let file = '%PDF-1.4\n';
  const offsets = objects.map((object, i) => {
    const at = file.length;
    file += `${i + 1} 0 obj\n${object}\nendobj\n`;
    return String(at).padStart(10, '0') + ' 00000 n \n';
  });
  return file + `xref\n0 7\n0000000000 65535 f \n${offsets.join('')}trailer\n<</Size 7/Root 1 0 R>>\nstartxref\n${file.length}\n%%EOF\n`;
}

const whole = path => `# ${path.split('/')[1]}\n\n${notes[path].join('\n\n')}\n`;

// Earlier versions of Project kickoff, as the app keeps them in its data folder
// (crates/core/src/history.rs): what the note said before each change, and who made it.
export function writeHistory(data, root) {
  const name = 'Projects/Project kickoff';
  const text = [whole(name)];
  const before = (...changes) => text.unshift(changes.reduce((text, [now, was]) => {
    if (!text.includes(now)) throw new Error('The kickoff note no longer says: ' + now);
    return text.replace(now, was);
  }, text[0]));
  before(['\n## Afterwards\n\nWrite up what we learnt, as [[How teams learn]] suggests.\n', '']);
  before(['build and Sam has the budget. [[Suppliers]] need a decision by the end of the month.', 'build. Sam has the budget.'],
    ['- [x] Book', '- [ ] Book'], [', with who watches each one. We read them again before the [[Team offsite]].', '.']);
  before([' and what we agreed to leave out is in [[Scope]]', '']);
  before(['before the summer', 'in the spring']);
  const who = [{by:'you'}, {by:'outside'}, {by:'assistant', name:'Claude', change:'replaced'}, {by:'you'}];
  const hash = (bytes, length) => createHash('sha256').update(bytes).digest('hex').slice(0, length);
  const dir = `${data}/History/${hash(root, 32)}/${hash(name + '.md', 32)}`;
  mkdirSync(dir, {recursive:true});
  writeFileSync(dir + '/note.json', JSON.stringify({folder:root, note:name + '.md'}));
  const now = new Date();
  writeFileSync(dir + '/versions.jsonl', who.map((by, i) => {
    const [days, hour, minute] = [[6, 15, 20], [3, 9, 5], [1, 11, 40], [1, 16, 10]][i];
    const at = new Date(now.getFullYear(), now.getMonth(), now.getDate() - days, hour, minute).getTime();
    const file = `${at}-${hash(text[i], 16)}.md.gz`;
    writeFileSync(dir + '/' + file, gzipSync(text[i]));
    return JSON.stringify({file, at, ...by}) + '\n';
  }).join(''));
}

export function writeNotes(dest) {
  const now = new Date();
  const save = (path, text, days) => {
    const file = dest + '/' + path;
    mkdirSync(file.slice(0, file.lastIndexOf('/')), {recursive:true});
    writeFileSync(file, text);
    const time = new Date(now.getFullYear(), now.getMonth(), now.getDate() - days, 9, 30);
    const when = time < now ? time : now;
    utimesSync(file, when, when);
  };
  const paths = Object.keys(notes);
  paths.forEach((path, i) => save(path + '.md', whole(path), i));
  save('assets/running-order.pdf', pdf(), 1);
  // The same few weeks of daily notes each time, so the map changes only when the app does.
  for (let i = 0; i < 40; i++) {
    const days = Math.floor(i * 2.3);
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - days);
    const name = [day.getFullYear(), day.getMonth() + 1, day.getDate()].map(n => String(n).padStart(2, '0')).join('-');
    const line = n => entries[(n + Math.floor(n / 5)) % entries.length].replace('X', paths[(n * 7) % paths.length].split('/')[1]);
    save(`Daily/${name}.md`, `# ${day.toLocaleDateString('en-GB', {weekday:'long', day:'numeric', month:'long', year:'numeric'}).replace(',', '')}\n\n${line(i)}${i % 3 ? '' : '\n\n' + line(i + 11)}\n`, days);
  }
}

// Ten weeks of daily notes with their times and todos, for the calendar of the daily notes.
export function writeDays(dest) {
  writeNotes(dest);
  const said = [
    'Call with Priya about the rehearsal', 'Read two chapters on the train', 'Moved the ferns out of the sun',
    'Three quotes in, and the dull one wins', 'Lunch with Sam', 'Walked the long way home',
    'Wrote up the interviews and sent them round', 'The first pass of the budget came in high',
    'Sketched the talk on one page', 'Rang the harbour office about the tables', 'Finished the checklist',
  ];
  const todos = ['Book the room', 'Post the parcel', 'Order the seeds', 'Thank the suppliers', 'Renew the library books'];
  const two = n => String(n).padStart(2, '0');
  const now = new Date();
  for (let i = 0; i < 70; i++) {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - i);
    const file = `${dest}/Daily/${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}.md`;
    // A weekend has less in it, and some days have no note.
    if (i % 9 === 4 || (day.getDay() === 0 && i % 2)) {
      rmSync(file, {force: true});
      continue;
    }
    const weekend = day.getDay() % 6 === 0;
    const count = weekend ? 1 : 1 + (i * 5 + 2) % 4;
    const list = i % 3 ? [] : [`- [${i % 2 || i > 7 ? 'x' : ' '}] ${todos[i % 5]}`];
    if (i % 6 === 0) list.push(`- [${i ? 'x' : ' '}] ${todos[(i + 2) % 5]}`);
    const times = Array.from({length: count}, (_, n) =>
      `## ${two(8 + n * 3 + i % 2)}:${two((i * 17 + n * 23) % 60)}\n\n${said[(i * 3 + n * 4) % said.length]}\n`);
    const title = day.toLocaleDateString('en-GB', {weekday:'long', day:'numeric', month:'long', year:'numeric'}).replace(',', '');
    writeFileSync(file, `# ${title}\n\n## Todo\n\n${list.map(todo => todo + '\n').join('')}${list.length ? '\n' : ''}${times.join('\n')}`);
  }
}

// Pieces of writing that say how far on they are, for a folder shown as a board.
export function writeArticles(dest) {
  writePlans(dest);
  mkdirSync(dest + '/Writing', {recursive:true});
  const now = new Date();
  [
    ['A month without tabs', 'draft', 'Thirty days with one window. What I missed, what I did not, and what I kept.'],
    ['The dull choice wins', 'idea', 'Hosting, tables and shoes. Three times the plain one was the right one.'],
    ['What nine calls taught us', 'draft', 'People want to find their last order. Everything else comes second.'],
    ['Letters to the harbour office', '', 'A piece about tides, tables and good manners.'],
    ['Reading the weather', 'published', 'Eight kinds of cloud, and what comes after each of them.'],
    ['Naming things badly', '', 'A list of names I have regretted, with dates.'],
    ['The second rehearsal', 'idea', 'The first shows what is wrong. The second shows whether you listened.'],
    ['Why paper has edges', 'published', 'You know how much is left. A screen never says.'],
    ['A checklist for one', 'idea', 'Do they still work when nobody reads them aloud?'],
  ].forEach(([title, status, text], i) => {
    const file = `${dest}/Writing/${title}.md`;
    writeFileSync(file, `${status && `---\nstatus: ${status}\n---\n`}# ${title}\n\n${text}\n`);
    const when = new Date(now.getFullYear(), now.getMonth(), now.getDate() - i * 3 - 1, 9, 30);
    utimesSync(file, when, when);
  });
}
// That folder as the app keeps it (crates/core/src/folders.rs).
export const boards = {Writing: {icon: 'pen-line', colour: 'red', board: {shown: true, columns: ['idea', 'draft', 'published']}}};

// Two headings of The garden year, folded, as the app keeps them (crates/core/src/folds.rs).
export const folds = {'Ideas/The garden year.md': ['Autumn', 'Spring', 'Winter'].map(text => ({level: 2, text}))};

// Todos with days, templates, a note that shows others and one with headings to fold, for the Todo page and Settings → Templates.
export function writePlans(dest) {
  writeNotes(dest);
  const on = days => {
    const now = new Date();
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() + days);
    return 'due:' + [day.getFullYear(), day.getMonth() + 1, day.getDate()].map(n => String(n).padStart(2, '0')).join('-');
  };
  const files = {
    'Projects/Launch checklist': `# Launch checklist\n\n- [ ] Tell customers what changes ${on(0)} at:15:30\n- [ ] Rehearse the way back ${on(3)} status:doing\n- [ ] Thank the suppliers\n`,
    'Projects/Project kickoff': `# Project kickoff\n\n- [ ] Send the migration plan round ${on(-2)}\n- [ ] Write the weekly update ${on(1)} every:week\n- [ ] Book the room ${on(6)}\n`,
    'Work/Budget 2027': `# Budget 2027\n\n- [ ] Compare the hosting quotes ${on(0)} status:doing\n- [ ] Ask Sam about training status:waiting\n\n## Where it goes\n\n| | This year | Next |\n|---|---:|---:|\n| Hosting | 4,200 | 2,900 |\n| Training | 1,500 | 1,500 |\n`,
    'Projects/Friday update': `# Friday update\n\nThe move is on time. This is the list for the night itself:\n\n![[The last hour]]\n\nHosting is still the easy saving:\n\n![[Budget 2027#Where it goes]]\n`,
    'Projects/The last hour': `# The last hour\n\nClose the shop at **22:00**, then work down this list. Priya reads and Sam answers.\n\n- [x] Rehearse it twice\n- [ ] Copy the orders\n- [ ] Move the address\n`,
    'Ideas/The garden year': `# The garden year\n\nWhat wants doing, and when.\n\n## Spring\n\nDig the beds over before the first warm week.\n\n- [x] Order the seeds\n- [ ] Turn the compost\n\n### Tools\n\nSharpen the spade.\n\n## Summer\n\nWater in the evening, never at noon. The beans need it most.\n\n- [ ] Tie in the sweet peas\n- [ ] Pick the courgettes while they are small\n\n### Holidays\n\nAsk next door about the tomatoes.\n\n## Autumn\n\nLeaves go on the heap.\n\n## Winter\n\nNothing much. Read about tulips.\n`,
    'Tides': String.raw`# How tall is the tide

The sea rises and falls about twice a day. At a time $t$ its height is near enough

$$
h(t) = h_0 + \sum_{k=1}^{n} A_k \cos\left(\frac{2\pi t}{T_k} + \varphi_k\right)
$$

where $h_0$ is the mean level and each $A_k$ is the size of one of the moon's or the sun's pulls. The largest has a period of $T_1 \approx 12.42$ hours.

## Between high and low

Sailors use a rule instead of the sum: of the whole range, the water moves

| Hour | 1 | 2 | 3 | 4 | 5 | 6 |
| --- | --- | --- | --- | --- | --- | --- |
| Share | $\frac{1}{12}$ | $\frac{2}{12}$ | $\frac{3}{12}$ | $\frac{3}{12}$ | $\frac{2}{12}$ | $\frac{1}{12}$ |

The tables cost $5 at the harbour office, or $8 with the chart.
`,
    'Templates/Day': '# {{day}}\n\n## Three things\n\n- [ ] \n- [ ] \n- [ ] \n\n## Notes\n',
    'Templates/Interview': '# {{title}}\n\n{{day}}\n\n## What they do\n\n- \n\n## What gets in the way\n\n- \n\n## Next\n\n- [ ] \n',
    'Templates/Meeting': '# {{title}}\n\n{{day}}, {{time}}\n\n## Who was there\n\n- \n\n## Notes\n\n## Actions\n\n- [ ] \n',
  };
  mkdirSync(dest + '/Templates', {recursive:true});
  // In the order above, an hour apart, and the templates long before the rest.
  Object.entries(files).forEach(([path, text], i) => {
    const file = dest + '/' + path + '.md';
    writeFileSync(file, text);
    const when = new Date(Date.now() - (path.startsWith('Templates/') ? 200 * 24 + i : i) * 3600000);
    utimesSync(file, when, when);
  });
}

// The saved pages of the Links screenshot. The sites are made up, and so are their pictures.
export const collections = {
  'Links/Cooking': { icon: 'utensils', colour: 'ochre', description: 'Things to make at the weekend' },
  'Links/Design': { icon: 'palette', colour: 'plum' },
  'Links/Walking': { icon: 'mountain', colour: 'forest' },
};
const links = [
  ['Design', 'Setting text in narrow columns', 'linehouse.example', 'How long a line should be, and what to do when it cannot be', '#type #reference', [38, 70, 83], 'lines'],
  ['Cooking', 'An overnight focaccia', 'slowoven.example', 'A wet dough with very little work in it', '#bread', [188, 108, 37], 'dots'],
  ['Walking', 'The coast path in five days', 'longwayround.example', 'Where to stop, where to eat and which bits to skip', '#holiday', [58, 90, 64], 'hills'],
  ['', 'Why small tools last', 'plainfiles.example', 'An essay on software that does one thing', '#reading', [73, 80, 87], 'lines'],
  ['Design', 'A field guide to paper', 'pressroom.example', 'Weights, finishes and what each is good for', '#paper #reference', [120, 90, 110], 'hills'],
  ['Cooking', 'Beans, properly', 'slowoven.example', 'Soak them, salt them early and do not hurry', '', [120, 50, 45], 'dots'],
  ['', 'Notes on keeping a notebook', 'marginalia.example', '', '#reading', null, ''],
  ['Walking', 'Reading the weather from clouds', 'hillsky.example', 'Eight kinds of cloud and what comes after them', '', [69, 104, 130], 'hills'],
];

// What the reader shows of the first of them. Made up as well.
const passage = 'A line that is easy to read holds between forty-five and ninety letters, with the spaces.';
const text = `## Highlights

> ${passage}

## Page text

Most columns are narrow because something else had to fit beside them. The words then have to make do, and it is the reader who pays.

## How long a line should be

${passage} Any longer, and the eye loses its place on the way back to the left. Any shorter, and it is always on the way back.

There are three things to try before you make the letters smaller:

- Give the column more room and take it from the margins.
- Set the text ragged on the right, so that the spaces stay even.
- Let long words break, with a hyphen, but never twice running.

## When it cannot be

A caption, a table or a note in the margin will always be narrow. Keep the lines close together there, and the sentences short.
`;

// A plain picture: a colour that gets lighter downwards, with lines, dots or hills on it.
function picture([red, green, blue], kind) {
  const [width, height] = [800, 420];
  const rows = Buffer.alloc(height * (width * 3 + 1));
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const on = {
      lines: x > 90 && y > 80 && y < 350 && y % 45 < 14 && x < 710 - (Math.floor(y / 45) * 97) % 260,
      dots: Math.hypot(x % 160 - 80, y % 140 - 70) < 44,
      hills: y > 250 + 70 * Math.sin(x / 130) || y > 330 + 40 * Math.sin(x / 70 + 2),
    }[kind];
    const lift = y / height * 40 + (on ? 55 : 0);
    rows.set([red, green, blue].map(c => Math.min(255, Math.round(c + lift))), y * (width * 3 + 1) + 1 + x * 3);
  }
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width);
  head.writeUInt32BE(height, 4);
  head.set([8, 2], 8);
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', head),
    chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}

export function writeLinks(dest) {
  mkdirSync(dest + '/assets', {recursive:true});
  links.forEach(([collection, title, host, about, tags, colour, kind], i) => {
    const folder = dest + '/Links' + (collection && '/' + collection);
    mkdirSync(folder, {recursive:true});
    const name = `link-${i + 1}.png`;
    if (colour) writeFileSync(dest + '/assets/' + name, picture(colour, kind));
    const words = colour ? `![${title}](${collection ? '../../' : '../'}assets/${name})` : title;
    const day = new Date();
    day.setDate(day.getDate() - 1 - i);
    const saved = [day.getFullYear(), day.getMonth() + 1, day.getDate()].map(n => String(n).padStart(2, '0')).join('-') + 'T09:30:00';
    writeFileSync(`${folder}/${title}.md`, `---\nsaved: ${saved}\n---\n# ${title}\n\n` +
      `[${words}](https://${host}/${i + 1} "${host}${about && ' · ' + about}")\n${tags && '\n' + tags + '\n'}${i ? '' : '\n' + text}`);
  });
}
