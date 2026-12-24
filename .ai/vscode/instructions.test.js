'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const instructions = require('./instructions.js');

const root = path.resolve(__dirname, '..', '..');

const PAGE = [
  '# Instructions',
  '',
  'One paragraph that',
  'runs over two lines.',
  '',
  '## Never',
  '',
  '- **Force push.** [The rule](docs/ci.md#enforcement)',
  '- Push anywhere but `development`,',
  '  on two lines. [Gone](docs/missing.md)',
  '',
  '> ## Quoted group',
  '>',
  '> 1. First step.',
  '> 2. Second <step>.',
  '',
].join('\n');

test('a page is read as groups of entries, each with the lines it came from', () => {
  const page = instructions.parse(PAGE);
  assert.equal(page.title, 'Instructions');
  assert.equal(page.lines, 15);
  assert.deepEqual(page.groups.map((group) => [group.heading, group.entries.length]), [
    ['', 1],
    ['Never', 2],
    ['Quoted group', 2],
  ]);
  const [first, second] = page.groups[1].entries;
  assert.deepEqual([first.start, first.end, first.kind], [7, 7, 'item']);
  assert.deepEqual([second.start, second.end], [8, 9]);
  assert.equal(page.groups[0].entries[0].raw, 'One paragraph that\nruns over two lines.');
  assert.deepEqual(instructions.links(second.raw), [{ label: 'Gone', target: 'docs/missing.md' }]);
});

test('the page shows each entry in plain form, marks a link that leads nowhere, and says its length', () => {
  const html = instructions.html({
    relative: 'AGENTS.md',
    text: PAGE,
    nonce: 'n0nce',
    cspSource: 'vscode-resource:',
    missing: ['docs/missing.md'],
    limit: { least: 150, most: 175 },
    edits: 0,
  });
  assert.match(html, /<b>Force push\.<\/b> <a href="#" class="link" data-open="docs\/ci\.md#enforcement"/);
  assert.match(html, /class="broken" data-open="docs\/missing\.md"/);
  assert.match(html, /1 link\(s\) lead nowhere/);
  assert.match(html, /15 lines: under the 150 to 175 it should have/);
  assert.match(html, /Second &lt;step&gt;\./, 'markup in the page never reaches the window');
  assert.match(html, /<textarea spellcheck="true">&gt; 2\. Second &lt;step&gt;\.<\/textarea>/, 'the box holds the entry as written');
  assert.match(html, /data-send="1" disabled/, 'nothing to send before a change is saved');
  assert.doesNotMatch(html, /script-src [^;]*unsafe/);
  assert.equal(instructions.lengthState(180, { least: 150, most: 175 }).level, 'bad');
  assert.equal(instructions.lengthState(160, { least: 150, most: 175 }).level, 'good');
});

test('an edit replaces exactly its entry, and is refused when the page moved or the text is empty', () => {
  const page = instructions.parse(PAGE);
  const entry = page.groups[1].entries[1];
  const next = instructions.applyEdit(PAGE, entry.start, entry.end, entry.raw, '- Push only to `development`.\n');
  const lines = next.split('\n');
  assert.equal(lines[8], '- Push only to `development`.');
  assert.equal(lines[7], PAGE.split('\n')[7], 'the entry before is untouched');
  assert.equal(lines[10], '> ## Quoted group', 'what follows moved up by the line that went');
  assert.throws(() => instructions.applyEdit(next, entry.start, entry.end, entry.raw, 'x'), /changed since/);
  assert.throws(() => instructions.applyEdit(PAGE, entry.start, entry.end, entry.raw, '  \n'), /empty/);
  const windows = PAGE.replace(/\n/g, '\r\n');
  assert.ok(instructions.applyEdit(windows, 7, 7, PAGE.split('\n')[7], '- x').includes('- x\r\n'));
  const record = instructions.editRecord({ stamp: '2026-12-24T10:00:00Z', relative: 'AGENTS.md', heading: 'Never', was: entry.raw, now: '- Push only.' });
  assert.match(record, /^### 2026-12-24T10:00:00Z edited AGENTS\.md\n\nUnder "Never"\.\n\nWas:\n\n    - Push anywhere/);
});

test('the instructions of this repository are read whole: every non-blank line is in an entry or a heading', () => {
  for (const relative of ['AGENTS.md', '.ai/AGENTS.md']) {
    const text = fs.readFileSync(path.join(root, relative), 'utf8');
    const page = instructions.parse(text);
    const lines = text.split(/\r?\n/);
    const covered = new Set();
    for (const group of page.groups) {
      for (const entry of group.entries) {
        for (let line = entry.start; line <= entry.end; line += 1) covered.add(line);
        assert.equal(lines.slice(entry.start, entry.end + 1).join('\n'), entry.raw);
      }
    }
    lines.forEach((line, index) => {
      const bare = line.replace(/^>\s?/, '').trim();
      if (bare === '' || /^#{1,4}\s/.test(bare) || /^-{3,}$/.test(bare)) return;
      assert.ok(covered.has(index), `${relative} line ${index + 1} is shown`);
    });
    assert.ok(page.groups.length >= 2, relative);
  }
});
