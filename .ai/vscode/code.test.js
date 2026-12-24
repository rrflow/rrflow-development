'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const code = require('./code.js');
const icons = require('./icons.js');

const root = path.resolve(__dirname, '..', '..');

const SOURCE = [
  '//! A branch merged into the store it left.',
  '//!',
  '//! More that is not the first sentence.',
  '',
  'use std::fmt;',
  '',
  '/// The key the fork is recorded under.',
  'pub const FORK_KEY: &str = "fork";',
  'const PRIVATE: u8 = 1;',
  '',
  '/// What a merge reports. See [`merge`].',
  '#[derive(Debug)]',
  'pub struct Report {',
  '    pub admitted: u64,',
  '}',
  '',
  'pub enum Refusal {',
  '    Conflict,',
  '}',
  '',
  'impl fmt::Display for Refusal {',
  '    fn fmt(&self, f: &mut fmt::Formatter<\'_>) -> fmt::Result {',
  '        let fn_like = "fn not_a_part";',
  '        write!(f, "<refused>")',
  '    }',
  '}',
  '',
  '/// Brings a branch\'s commits into the first store. It is refused whole on a conflict.',
  'pub fn merge(first: &Store) -> Report {',
  '    todo!()',
  '}',
  '',
  'pub(crate) fn helper() {}',
  '',
  '#[cfg(test)]',
  'mod tests {',
  '    #[test]',
  '    fn merges() {}',
  '}',
].join('\n');

test('a file says what it is for, and its parts are found with their own words', () => {
  assert.equal(code.describe('fold.rs', SOURCE), 'A branch merged into the store it left.');
  assert.equal(code.describe('Cargo.toml', '[package]'), 'What this part is called, and what it is built from.');
  const { parts, tests, lines } = code.outline(SOURCE);
  assert.equal(lines, 39);
  assert.equal(tests, 1);
  assert.deepEqual(
    parts.map((part) => [part.kind, part.name, part.open, part.line]),
    [
      ['constant', 'FORK_KEY', true, 8],
      ['constant', 'PRIVATE', false, 9],
      ['shape', 'Report', true, 13],
      ['choice', 'Refusal', true, 17],
      ['function', 'Refusal.fmt', false, 22],
      ['function', 'merge', true, 29],
      ['function', 'helper', false, 33],
      ['part', 'tests', false, 36],
    ],
  );
  assert.equal(parts[2].says, 'What a merge reports.');
  assert.equal(parts[5].says, "Brings a branch's commits into the first store.");
  assert.deepEqual([parts[2].line, parts[2].end], [13, 15], 'a part ends before the next one\'s comment');
});

test('files get a plain word and an icon, and the tree nests folders', () => {
  assert.deepEqual(code.fileKind('src/lib.rs'), { icon: 'entry', word: 'the way in' });
  assert.equal(code.fileKind('tests/merge.rs').icon, 'test');
  assert.equal(code.fileKind('Cargo.toml').icon, 'settings');
  assert.equal(code.fileKind('src/fold.rs').word, 'code');
  const node = code.tree([
    { path: 'src/fold.rs', bytes: 10, says: '' },
    { path: 'Cargo.toml', bytes: 5, says: '' },
    { path: 'src/backup/plan.rs', bytes: 7, says: '' },
  ]);
  assert.deepEqual(node.files.map((file) => file.name), ['Cargo.toml']);
  assert.deepEqual([...node.folders.get('src').folders.keys()], ['backup']);
});

test('the page carries the icons once, the tree, and no code until a file is opened', () => {
  const page = code.html({
    boundary: { name: 'alpha', component: 'rrflowAlpha', code: 'rrflow/alpha' },
    files: [
      { path: 'src/fold.rs', bytes: 2048, says: 'A branch <merged>.' },
      { path: 'Cargo.toml', bytes: 300, says: '' },
    ],
    records: [{ label: 'What it is', path: '.ai/docs/alpha/README.md' }],
    nonce: 'n0nce',
    cspSource: 'vscode-resource:',
  });
  assert.equal((page.match(/<symbol id="i-/g) || []).length, Object.keys(icons.ICONS).length, 'every icon, once');
  assert.match(page, /<use href="#i-folder"\/>/);
  assert.match(page, /data-load="src\/fold\.rs"/);
  assert.match(page, /A branch &lt;merged&gt;\./);
  assert.match(page, /2 file\(s\), 2 KB/);
  assert.doesNotMatch(page, /<pre>/, 'no code is sent with the page');
  assert.doesNotMatch(page, /script-src [^;]*unsafe/);

  const inside = code.fileHtml('src/fold.rs', SOURCE);
  assert.match(inside, /39 lines · 8 part\(s\), 4 that other code may use · 1 test\(s\)/);
  assert.match(inside, /data-code="src\/fold\.rs" data-from="29" data-to="31"/);
  const lines = code.codeHtml('src/fold.rs', SOURCE, 22, 25);
  assert.match(lines, /<span class="n">24<\/span>        write!\(f, &quot;&lt;refused&gt;&quot;\)/, 'code is shown as text, never as markup');
  assert.match(code.codeHtml('x.rs', Array(200).fill('x').join('\n'), 1, 200), /120 more line\(s\)/);
});

test('every icon is a drawing of its own, and an unknown name falls back to a file', () => {
  for (const [name, shape] of Object.entries(icons.ICONS)) {
    assert.match(shape, /^<(path|rect|circle)/, name);
    assert.doesNotMatch(shape, /script|href|style|on[a-z]+=/i, name);
  }
  assert.match(icons.icon('nothing-like-this'), /#i-file/);
  assert.match(icons.icon('test', 'tests'), /role="img" aria-label="tests"/);
});

test('the two example boundaries of this repository are read: every Rust file gives parts', () => {
  for (const folder of ['rrflow/db/src', 'rrflow/lsm/src']) {
    const files = fs.readdirSync(path.join(root, folder)).filter((name) => name.endsWith('.rs'));
    assert.ok(files.length >= 3, folder);
    let described = 0;
    for (const name of files) {
      const source = fs.readFileSync(path.join(root, folder, name), 'utf8');
      const read = code.outline(source);
      assert.ok(read.parts.every((part) => part.end >= part.line && part.end <= read.lines), `${folder}/${name}`);
      if (code.describe(name, source.slice(0, 4096))) described += 1;
    }
    assert.ok(described >= files.length / 2, `${folder}: most files say what they are for (${described} of ${files.length})`);
  }
});
