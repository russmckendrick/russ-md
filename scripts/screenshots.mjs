// Capture only the driver's app window. All notes, settings and output stay under target.
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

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

const pictures = [];
for (const mode of ['light', 'dark']) {
  const data = run + '/' + mode;
  mkdirSync(data);
  mkdirSync(data + '/clients');
  const commands = [
    'wait 800', 'key secondary-e', 'wait 350', 'frame 3',
    'screenshot ' + data + '/today.png',
    'key secondary-k', 'wait 150', 'type Diagrams', 'wait 200', 'key enter',
    'wait 900', 'frame 3', 'screenshot ' + data + '/diagram.png', 'quit',
  ];
  const output = execFileSync('target/debug/russmd', [
    '--notes', resolve(notes), '--data-dir', resolve(data),
    '--clients-home', resolve(data + '/clients'), '--no-hotkeys',
    '--theme', 'paper-' + mode, '--glass', '100',
  ], {
    env: {...process.env, GPUI_KIT_DRIVER:'stdin', GPUI_KIT_DRIVER_SIZE:'1260x860',
      RUSSMD_DRIVER_REDUCE_MOTION:'1'},
    input: commands.join('\n') + '\n', encoding:'utf8', timeout:45000,
  });
  const replies = output.trim().split('\n').map(line => JSON.parse(line));
  if (replies.some(r => !r.ok) || replies.filter(r => r.path).length !== 2 ||
      JSON.parse(read(data + '/last-note.json')).note !== diagram) {
    throw new Error('Could not capture both notes in Paper ' + mode + '\n' + output);
  }
  for (const note of ['today', 'diagram']) {
    const name = note + '-' + mode + '.png';
    execFileSync('sips', ['-Z', '1600', data + '/' + note + '.png', '--out', run + '/' + name]);
    pictures.push(name);
  }
}
mkdirSync('target/screenshots', {recursive:true});
for (const name of pictures) renameSync(run + '/' + name, 'target/screenshots/' + name);
rmSync(run, {recursive:true});
console.log('Captured ' + pictures.join(', ') + ' in target/screenshots');
