import test from 'node:test';
import assert from 'node:assert/strict';
// The copy scripts/site.sh stages beside node_modules, where marked is.
import {convert} from '../target/site-build/src/tools/convert.js';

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
