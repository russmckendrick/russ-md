// Capture only the driver's app window. All notes, settings and output stay under target.
import { execFile, execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { boards, collections, folders, folds, writeArticles, writeDays, writeHistory, writeLinks, writeNotes, writePlans } from './screenshot-notes.mjs';

process.chdir(fileURLToPath(new URL('../', import.meta.url)));
execFileSync('cargo', ['build', '--locked', '-p', 'russmd-app', '--features', 'driver'], {stdio:'inherit'});
const run = mkdtempSync('target/screenshots-');
const notes = run + '/notes';
execFileSync('scripts/sample-notes.sh', [notes], {stdio:'inherit'});
const read = path => readFileSync(path, 'utf8');

// Leave room for the full code block and the bottom of the flowchart.
const day = execFileSync('date', ['+%F'], {encoding:'utf8'}).trim();
const today = notes + '/Daily/' + day + '.md';
const diagram = 'Work/Projects/Diagrams.md';
function prepare(file, content) {
  const {atime, mtime} = statSync(file);
  writeFileSync(file, content);
  utimesSync(file, atime, mtime);
}
const [title, morning, tasks, afternoon] = read(today).split(/^## /m);
prepare(today, title.trim() + '\n## Todo\n' + tasks.slice(tasks.indexOf('- [x]')).trim() +
  '\n\n## ' + morning.trim().replaceAll('\n\n', '\n') +
  '\n\n## ' + afternoon.trim().replace('\n\n', '\n') + '\n');
const flow = read(notes + '/' + diagram).match(/\x60{3}mermaid[\s\S]*?\x60{3}/);
if (!flow) throw new Error('The sample flowchart is missing');
prepare(notes + '/' + diagram, '# Diagrams\nHow Russ.MD handles changes to an open note.\n## Flowchart\n' + flow[0] + '\n');

const linked = run + '/linked';
writeNotes(linked);
// The saved pages have a folder of their own, so that the other pictures do not count them.
const kept = run + '/kept';
writeNotes(kept);
writeLinks(kept);
const plans = run + '/plans';
writePlans(plans);
// Typed in, so it has notes of its own for each of its runs.
const typed = run + '/typed';
for (const mode of ['light', 'dark']) writePlans(typed + mode);
const articles = run + '/articles';
writeArticles(articles);
const diary = run + '/diary';
writeDays(diary);

const open = title => ['key secondary-k', 'wait 200', 'type ' + title, 'wait 300', 'key enter', 'wait 900'];
const read_view = ['key secondary-e', 'wait 350'];
// Each set is one run of the app. `last` is the note it must end on, which shows that the
// keys went where they were meant to.
const sets = [
  { notes, last: diagram, shots: {
    inline: ['wait 1000'],
    source: open('Edit as Source'),
    // Fold the daily note's Todo heading in the Source gutter, then restore it.
    'source-folded': ['click 515 101', 'move 620 40', 'wait 450'],
    today: ['click 515 101', 'wait 350', ...open('Edit Inline'), ...read_view],
    sidebar: open('Show or Hide Note List'),
    focus: open('Show or Hide Sidebar'),
    list: open('Show or Hide Note List'),
    // Restore both columns before using document coordinates below.
    diagram: [...open('Show or Hide Sidebar'), ...open('Diagrams')],
    editing: [...read_view, 'click 808 391', 'wait 400'],
  } },
  { notes: linked, last: 'Projects/Launch checklist.md', shots: {
    explore: ['wait 1200', ...open('Explore Notes'), 'wait 2500'],
    links: ['key escape', ...open('Project kickoff'), ...open('Explore Links of Note'), 'wait 1200', 'key escape', 'wait 400', 'click 784 25', 'wait 1500'],
    info: [...open('Project kickoff'), ...read_view, 'key secondary-shift-i', 'wait 900'],
    history: [...open('Show Earlier Versions'), 'key down', 'wait 200', 'key down', 'wait 500', 'key enter', 'wait 700'],
    folder: ['key escape', 'wait 400', 'key secondary-shift-i', 'wait 400', 'click 75 394', 'wait 400', ...open('Customise Folder')],
    callouts: ['key escape', 'wait 300', ...open('Launch checklist'), 'key secondary-alt-3', 'wait 1500'],
  } },
  { notes: kept, last: 'Daily/' + day + '.md', shots: {
    saved: ['wait 1200', ...open('Show Links'), 'wait 1500'],
    reading: ['key space', 'wait 500', 'key secondary-e', 'wait 1200'],
  } },
  { notes: plans, last: 'Tides.md', settings: {todos_by_week: false}, shots: {
    todo: ['wait 1200', ...open('Show Todo'), 'wait 600'],
    calendar: [...open('Show Todos as a Calendar'), 'wait 600'],
    maths: [...open('How tall is the tide'), ...read_view, 'wait 400'],
  } },
  { notes: plans, last: 'Ideas/The garden year.md', shots: {
    embed: ['wait 1200', ...open('Friday update'), ...read_view, 'wait 500'],
    folding: [...open('The garden year'), 'wait 300'],
  } },
  { notes: linked, last: 'Projects/Project kickoff.md', settings: {searches: [
    {name: 'Changed this week', words: 'changed:week'}, {name: 'Suppliers', words: 'suppliers'}, {name: 'The checklist', words: 'checklist'},
  ]}, shots: {
    search: ['wait 1200', ...open('Project kickoff'), ...read_view, ...open('Search: Suppliers'), 'wait 400'],
  } },
  { notes: plans, last: 'Daily/' + day + '.md', settings: {todos_by_week: true}, shots: {
    week: ['wait 1200', ...open('Show Todo'), ...open('Show Todos as a Calendar'), 'wait 600'],
  } },
  { notes: plans, last: 'Daily/' + day + '.md', settings: {todos_as_board: true, show_done_todos: true, board_columns: ['Doing', 'Waiting']}, shots: {
    board: ['wait 1200', ...open('Show Todo'), 'wait 600', ...open('Show or Hide Note List'), 'wait 600'],
  } },
  { notes: articles, last: 'Daily/' + day + '.md', shots: {
    statuses: ['wait 1200', ...open('Show or Hide Note List'), 'click 75 487', 'wait 900'],
  } },
  { notes: diary, last: 'Daily/' + day + '.md', settings: {days_by_week: false}, shots: {
    days: ['wait 1200', ...open('Show Daily Notes as a Calendar'), 'wait 600'],
    'days-week': [...open('Show Daily Notes by Week'), 'wait 600'],
  } },
  { notes: typed, last: 'Work/Budget 2027.md', shots: {
    templates: ['wait 1200', ...open('Budget 2027'), 'key secondary-alt-n', 'wait 900'],
    // In Inline: Source draws a selection only in the window in front.
    formatting: ['key escape', 'wait 400', ...open('Edit Inline'), 'click 640 176 count=2', 'wait 500'],
    slash: ['key escape', 'wait 200', ...open('Edit as Source'), 'click 700 780', 'wait 200', 'key secondary-down', 'key enter', 'key enter', 'type /', 'wait 600'],
  } },
  // Settings, at the size it has in the app.
  { notes: plans, last: 'Daily/' + day + '.md', size: '720x620', settings: {daily_template: 'Day.md'}, shots: {
    appearance: ['wait 1200', 'key secondary-,', 'wait 900', 'target Settings', 'click label:Appearance', 'wait 900'],
    todos: ['click label:Todos', 'wait 600'],
  } },
];

// The runs share nothing but the notes, which none of them changes, so they go side by side.
async function capture(mode, set) {
  const {last, shots, size = '1260x860', settings} = sets[set];
  const notes = sets[set].notes === typed ? typed + mode : sets[set].notes;
  const data = run + '/' + mode + set;
  mkdirSync(data + '/clients', {recursive:true});
  if (set === 0) writeFileSync(data + '/settings.json', JSON.stringify({editor_style: 'inline'}));
  if (settings) writeFileSync(data + '/settings.json', JSON.stringify(settings));
  if (set > 0) {
    writeFileSync(data + '/folders.json', JSON.stringify({roots: {[resolve(notes)]: {folders: {...folders, ...(notes === kept && collections), ...(notes === articles && boards)}}}}));
    writeHistory(data, resolve(notes));
    if (notes === plans || notes.startsWith(typed)) writeFileSync(data + '/folds.json', JSON.stringify({folders: {[resolve(notes)]: folds}}));
  }
  const commands = Object.entries(shots).flatMap(([name, steps]) =>
    [...steps, 'frame 3', 'screenshot ' + data + '/' + name + '.png']);
  const running = promisify(execFile)('target/debug/russmd', [
    '--notes', resolve(notes), '--data-dir', resolve(data),
    '--clients-home', resolve(data + '/clients'), '--no-hotkeys',
    '--theme', 'pro-' + mode, '--glass', '100',
  ], {
    env: {...process.env, GPUI_KIT_DRIVER:'stdin', GPUI_KIT_DRIVER_SIZE:size,
      RUSSMD_DRIVER_REDUCE_MOTION:'1'},
    encoding:'utf8', timeout:120000,
  });
  running.child.stdin.end([...commands, 'quit'].join('\n') + '\n');
  const {stdout: output} = await running;
  const names = Object.keys(shots);
  const replies = output.trim().split('\n').map(line => JSON.parse(line));
  if (replies.some(r => !r.ok) || replies.filter(r => r.path).length !== names.length ||
      JSON.parse(read(data + '/last-note.json')).note !== last) {
    throw new Error('Could not capture ' + names.join(', ') + ' in Pro ' + mode + '\n' + output);
  }
  return names.map(note => {
    const name = note + '-' + mode + '.png';
    execFileSync('sips', ['-Z', '1600', data + '/' + note + '.png', '--out', run + '/' + name]);
    return name;
  });
}
// Limit concurrent GPUI windows so one busy run cannot starve another.
// With names, such as `slash`, only the runs that have those pictures are made again.
const wanted = process.argv.slice(2);
const chosen = [...sets.keys()].filter(set =>
  wanted.length === 0 || wanted.some(name => name in sets[set].shots));
const jobs = chosen.flatMap(set => ['light', 'dark'].map(mode => () => capture(mode, set)));
const pictures = [];
for (let i = 0; i < jobs.length; i += 4) {
  pictures.push(...(await Promise.all(jobs.slice(i, i + 4).map(job => job()))).flat());
}
mkdirSync('target/screenshots', {recursive:true});
for (const name of pictures) renameSync(run + '/' + name, 'target/screenshots/' + name);
rmSync(run, {recursive:true});
console.log('Captured ' + pictures.join(', ') + ' in target/screenshots');
