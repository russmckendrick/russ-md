import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
// The copy scripts/site.sh stages beside node_modules, where marked is.
import {convert, page} from '../target/site-build/src/tools/convert.js';
import {inspect} from '../target/site-build/src/tools/inspect.js';
import {formats, fromSheet, readTable} from '../target/site-build/src/tools/table.js';
import {complaint, readMatter, write} from '../target/site-build/src/tools/matter.js';
import {mend, unfenced} from '../target/site-build/src/tools/mend.js';
import {engine} from '../target/site-build/src/tools/engine.js';
import {examples} from '../target/site-build/src/tools/examples.js';
import {render} from '../target/site-build/node_modules/pele/dist/pele.js';

const preview = (source, kind = 'document') => convert(source, kind).preview;
const text = (source, kind = 'plain') => convert(source, kind).text;

test('a document keeps its headings, lists, links and tables', () => {
  assert.equal(preview('## Plan\n\nA **bold** and *soft* [link](https://a.example/?x=1&y=2).'),
    '<h2>Plan</h2><p>A <b>bold</b> and <i>soft</i> <a href="https://a.example/?x=1&amp;y=2">link</a>.</p>');
  assert.equal(preview('3. a\n   - b\n4. c'), '<ol start="3"><li>a<ul><li>b</li></ul></li><li>c</li></ol>');
  assert.equal(preview('- a\n\n- b\n\n  more'), '<ul><li>a</li><li>b<p>more</p></li></ul>');
  assert.equal(preview('- [x] done\n- [ ] **next**'), '<ul><li class="task">☑ done</li><li class="task">☐ <b>next</b></li></ul>');
  assert.equal(preview('- [x] done\n\n- [ ] next'), '<ul><li class="task">☑ done</li><li class="task">☐ next</li></ul>');
  assert.equal(preview('|a|b|\n|-|-:|\n|`x\\|y`|2|'),
    '<table><thead><tr><th>a</th><th align="right">b</th></tr></thead><tbody><tr><td><code>x|y</code></td><td align="right">2</td></tr></tbody></table>');
});

test('only the clipboard copy of a document has styles', () => {
  const table = '|a|\n|-|\n|1|';
  assert.match(convert(table, 'document').html, /<td style="border:1px solid/);
  assert.doesNotMatch(convert(table, 'document').preview + convert(table, 'slack').html, /style=/);
});

test('nothing in the source becomes markup', () => {
  const hostile = [
    '<script>alert(1)</script>', 'a <img src=x onerror=alert(1)> b', '[a](javascript:alert(1))',
    '[a](java&#115;cript:alert(1))', '![a](data:text/html,x)', '[a](https://x.example/"onclick="y)',
    '```\n</pre><script>1</script>\n```', '`<b onclick=1>`', '<details open ontoggle=alert(1)>\n<summary>S</summary>\n</details>',
    '|<svg onload=1>|\n|-|\n|<iframe src=x>|', '&lt;script&gt;', '<<b>script>alert(1)<</b>/script>',
  ];
  const allowed = /^<\/?(?:h[1-6]|p|b|i|s|code|pre|br|hr|ul|ol|li|blockquote|table|thead|tbody|tr|th|td|a)(?: (?:href="(?:https?:\/\/|mailto:)[^"<>]*"|align="\w+"|start="\d+"))*>$/;
  for (const source of hostile) for (const kind of ['document', 'slack']) {
    for (const [tag] of preview(source, kind).matchAll(/<[^>]*>?/g)) assert.match(tag, allowed, source);
  }
  assert.equal(preview('&lt;b&gt; &amp; `&lt;`'), '<p>&lt;b&gt; &amp; <code>&amp;lt;</code></p>');
});

test('HTML that only marks text is read through', () => {
  assert.equal(preview('|a|\n|-|\n|x<br>y|').match(/<td>.*<\/td>/)[0], '<td>x<br>y</td>');
  assert.equal(preview('H<sub>2</sub>O <!-- note -->'), '<p>H2O </p>');
  assert.equal(preview('<details><summary>More</summary>\n\nBody\n\n</details>'), '<p>More</p><p>Body</p>');
});

test('an address that leads nowhere outside the source is left out', () => {
  assert.equal(preview('[a](/x) [b](#y) ![c](z.png)'), '<p>a b c</p>');
  assert.equal(preview('![A chart](https://a.example/c.png)'), '<p><a href="https://a.example/c.png">A chart</a></p>');
  assert.equal(preview('[![Badge](https://a.example/b.svg)](https://a.example)'), '<p><a href="https://a.example">Badge</a></p>');
});

test('Slack gets bold headings, and tables as text', () => {
  assert.equal(preview('# A **b**', 'slack'), '<p><b>A <b>b</b></b></p>');
  assert.equal(text('# A **b**\n\n**c** *d* ~~e~~ `f`\n\n> q\n\n```sh\ng\n```', 'slack'),
    '*A b*\n\n*c* _d_ ~e~ `f`\n\n> q\n\n```\ng\n```');
  assert.equal(preview('|Item|Cost|\n|-|-:|\n|**Tea**|£2|\n|Coffee|£10|', 'slack'),
    '<pre>Item    Cost\n------  ----\nTea       £2\nCoffee   £10</pre>');
});

test('a wide table becomes a list for each row', () => {
  const long = 'word '.repeat(20).trim();
  const source = `|Name|Why|Note|\n|-|-|-|\n|One|${long}||`;
  assert.equal(preview(source, 'slack'), `<p><b>One</b></p><ul><li>Why: ${long}</li></ul>`);
  assert.equal(text(source), `One\n\n• Why: ${long}`);
  assert.match(preview(source), /<table>/);
});

test('plain text has no marks and keeps its shape', () => {
  assert.equal(text('# Title\n\n**a** [b](https://c.example) <https://d.example>\\*\n\n1. one\n   - two\n     - three\n2. four'),
    'Title\n\na b (https://c.example) https://d.example*\n\n1. one\n    ◦ two\n        • three\n2. four');
  assert.equal(text('- [x] a\n- [ ] b'), '☑ a\n☐ b');
  assert.equal(text('Tom &amp; Jerry &mdash; &#169; &unknown;'), 'Tom & Jerry — © &unknown;');
  assert.equal(text('|名|b|\n|-|-|\n|a|c|'), '名   b\n---  ---\na    c');
});

test('callouts start with their name', () => {
  assert.equal(preview('> [!NOTE]\n> Mind the **gap**'), '<blockquote><p><b>Note</b><br>Mind the <b>gap</b></p></blockquote>');
  assert.equal(preview('> [!tip] Shortcut'), '<blockquote><p><b>Tip</b> Shortcut</p></blockquote>');
});

test('a whole answer in a markdown block is unwrapped, and front matter left out', () => {
  assert.equal(preview('```markdown\n# A\n\n```sh\nls\n```\n```'), '<h1>A</h1><pre>ls</pre>');
  assert.equal(preview('```md\r\n**a**\r\n```\r\n'), '<p><b>a</b></p>');
  assert.equal(preview('```markdown\n# A\n```\n\nand\n\n```\nb\n```'), '<pre># A</pre><p>and</p><pre>b</pre>');
  assert.equal(preview('```js\na\n```'), '<pre>a</pre>');
  assert.equal(preview('---\ntitle: A\ntags: [b]\n---\nBody'), '<p>Body</p>');
  assert.equal(preview('---\n\nBody'), '<hr><p>Body</p>');
});

test('empty and unfinished markdown is taken as it comes', () => {
  for (const kind of ['document', 'slack', 'plain']) {
    assert.equal(convert('', kind).text, '');
    for (const source of ['**a', '```\nopen', '|a|b|\n|-|', '- ', '- [ ]', '> ', '[a](', '#']) convert(source, kind);
  }
});

test('a web page has anchors, languages, boxes and images, and no scripts', () => {
  const {html, preview} = page('# A & B\n\n## Same\n\n## Same\n\n[down](#same-1) [file](notes/b.md)\n\n- [x] done\n\n```js\n<b>\n```\n\n![Alt](a.png)');
  assert.equal(html, '<h1 id="a--b">A &amp; B</h1><h2 id="same">Same</h2><h2 id="same-1">Same</h2><p><a href="#same-1">down</a> <a href="notes/b.md">file</a></p>'
    + '<ul><li class="task"><input type="checkbox" disabled checked> done</li></ul><pre><code class="language-js">&lt;b&gt;\n</code></pre><p><img src="a.png" alt="Alt"></p>');
  // The preview has no names that could clash with the page's own, and fetches no image.
  assert.doesNotMatch(preview, / id=|<img/);
  for (const link of ['javascript:alert(1)', '<java\tscript:alert(1)>', '< javascript:alert(1)>', 'JaVaScRiPt:alert(1)', 'data:text/html,x', 'vbscript:x']) {
    assert.doesNotMatch(page(`[a](${link}) ![b](${link})`).html, /<a|<img/, link);
  }
  assert.doesNotMatch(page('<img src=x onerror=alert(1)>\n\n```"onload="x\na\n```\n\n# "><script>').html, /<img|onload|<script/);
});

test('links and headings are checked, with the lines they are on', () => {
  const source = '---\ntitle: A\n---\n# One\n\n[ok](#two) [gone](#three)\n\n## Two\n\n- item\n- ![](a.png)\n\n## Two\n\n[x]()\n\n[y](javascript:z)\n\n[open](https://a.example';
  const {findings, headings, links} = inspect(source);
  assert.deepEqual(findings.map(({kind, line}) => [kind, line]), [['Missing heading', 6], ['Image without a description', 11],
    ['Repeated heading', 13], ['Empty link', 15], ['Unusual address', 17], ['Unfinished link', 19]]);
  assert.deepEqual(headings.map(({anchor, line}) => [anchor, line]), [['one', 4], ['two', 8], ['two-1', 13]]);
  assert.equal(links, 6);
  assert.deepEqual(inspect('# Café 5\n\n[a](#caf%C3%A9-5) [b](#top) [c](#mark)\n\n<a id="mark"></a>').findings, []);
  assert.match(inspect('# My Plan\n\n[a](#My_Plan)').findings[0].why, /#my-plan/);
  // The same words twice are still two places.
  assert.deepEqual(inspect('[a](#x)\n\n[a](#x)').findings.map(f => f.line), [1, 3]);
});

test('a table is read from markdown, a spreadsheet, CSV and JSON', () => {
  const rows = source => readTable(source).rows;
  assert.deepEqual(readTable('Before\n\n| a | b |\n|:-:|--:|\n| x\\|y | 1<br>2 |\n| z |\n\nAfter'),
    {rows: [['a', 'b'], ['x|y', '1\n2'], ['z', '']], align: ['center', 'right'], header: true});
  assert.deepEqual(rows('a\tb, c\r\n1\t2'), [['a', 'b, c'], ['1', '2']]);
  assert.deepEqual(rows('name,note\n"Lee, Jo","two\nlines and ""quotes"""\nSam, x '), [['name', 'note'], ['Lee, Jo', 'two\nlines and "quotes"'], ['Sam', 'x']]);
  assert.deepEqual(rows('a;b\n1,5;2'), [['a', 'b'], ['1,5', '2']]);
  assert.deepEqual(rows('[{"a":0,"b":false},{"a":null,"c":[1]}]'), [['a', 'b', 'c'], ['0', 'false', ''], ['', '', '[1]']]);
  assert.deepEqual(rows('[not json]'), [['[not json]']]);
  assert.throws(() => readTable(' \n'), /nothing/);
  assert.deepEqual(fromSheet([['a', null], [new Date('2026-01-02'), null], [null, null], [0, null]]).rows, [['a'], ['2026-01-02'], ['0']]);
});

test('a table is written in each format and read back the same', () => {
  const table = {rows: [['Name', 'Cost'], ['a|b', '1'], ['"q", x', 'two\nlines']], align: [null, 'right'], header: true};
  assert.equal(formats.markdown.write(table), '| Name   |         Cost |\n| ------ | -----------: |\n| a\\|b   |            1 |\n| "q", x | two<br>lines |');
  for (const format of ['markdown', 'csv', 'tsv', 'json']) assert.deepEqual(readTable(formats[format].write(table)).rows, table.rows, format);
  const bare = {...table, header: false};
  assert.deepEqual(readTable(formats.markdown.write(bare)), bare);
  assert.match(formats.html.write({...table, rows: [['<b>', '&']]}), /<th>&lt;b&gt;<\/th>\n      <th style="text-align:right">&amp;<\/th>/);
  assert.match(formats.latex.write({...table, rows: [['50% \\ {a}', 'b_c']]}), /50\\% \\textbackslash\{\} \\\{a\\\} & b\\_c/);
  assert.deepEqual(JSON.parse(formats.json.write({...table, rows: [['a', 'a', ''], ['1', '2', '3']]})), [{a: '1', 'a 2': '2', 'Column 3': '3'}]);
});

test('front matter is written, read and kept whole', () => {
  const data = {title: 'Notes: one', date: '2026-01-02', tags: ['a', 'b c'], draft: true};
  assert.equal(write(data, 'yaml'), "---\ntitle: 'Notes: one'\ndate: 2026-01-02\ntags:\n  - a\n  - b c\ndraft: true\n---");
  assert.equal(write(data, 'toml'), '+++\ntitle = "Notes: one"\ndate = 2026-01-02\ntags = [ "a", "b c" ]\ndraft = true\n+++');
  for (const format of ['yaml', 'toml', 'json']) assert.deepEqual(readMatter(write({...data, extra: {deep: [1]}}, format)), {format, data: {...data, extra: {deep: [1]}}});
  assert.deepEqual(readMatter('---\ntitle: A\n---\n\n# Body\n\n---\n').data, {title: 'A'});
  assert.equal(write({title: '', tags: []}, 'yaml'), '---\n---');
  for (const bad of ['# Not', '---\ntitle: A', '---\na: [\n---', '{', '---\n- a\n---']) assert.throws(() => readMatter(bad), Error, bad);
  assert.equal(complaint(data), '');
  assert.match(complaint({title: ' '}), /title/);
  assert.match(complaint({title: 'a', tags: 'b'}), /list/);
  assert.match(complaint({title: 'a', date: 'soon'}), /date/);
});

test('a flowchart with bare brackets in its labels is mended so that it draws', () => {
  const broken = 'flowchart TD\n  A[Start (now)] --> B{Is it "ok"?}\n  B -->|Yes (all)| C(Save: file)\n  B -- no --> D[a\\nb]';
  assert.throws(() => render(broken));
  assert.equal(mend(broken), 'flowchart TD\n  A["Start (now)"] --> B{"Is it #quot;ok#quot;?"}\n  B -->|"Yes (all)"| C("Save: file")\n  B -- no --> D["a<br>b"]');
  assert.match(render(mend(broken)).svg, /^<svg/);
  // Shapes, and what is quoted already, are left as they are.
  for (const fine of ['flowchart LR\n  A([Go]) --> B[(Store)] --> C((x)) --> D{{y}} --> E[/z/]', 'graph TD\n  A["a (b)"] --> B', 'sequenceDiagram\n  A->>B: hi (there)']) {
    assert.equal(mend(fine), null, fine);
    assert.match(render(fine).svg, /^<svg/);
  }
  assert.equal(mend('```mermaid\npie\n "a":1\n```'), 'pie\n "a":1');
});

test('a fence round a diagram is kept apart from it', () => {
  for (const source of ['pie\n "a":1\n', '```mermaid\npie\n "a":1\n```\n', '\n```\npie\n```']) {
    const {before, body, after} = unfenced(source);
    assert.equal(before + body + after, source);
    assert.match(body, /^pie/);
    assert.doesNotMatch(body, /```/);
  }
});

test('the diagram editor opens and changes the examples it is for', async () => {
  const ask = await engine(await WebAssembly.compile(readFileSync('target/site-build/src/tools/editor.wasm')));
  for (const [kind, {source}] of Object.entries(examples)) {
    const opened = ask({do: 'open', source, dark: true});
    if (['gantt', 'pie'].includes(kind)) {
      assert.ok(!opened.sketch, kind);
      assert.match(render(source).svg, /^<svg/);
      continue;
    }
    assert.match(opened.svg, /^<svg[^>]* width="/, kind);
    const {part} = opened.sketch.parts.find(({part}) => 'node' in part);
    const {source: made} = ask({do: 'edit', edit: {label: {part, text: 'Changed'}}});
    assert.match(made, /Changed/, kind);
    assert.ok(ask({do: 'open', source: made, dark: false}).sketch, kind);
  }
});
