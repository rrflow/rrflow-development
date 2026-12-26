// The search for instruction files and templates: what a path is, where it is
// expected, and a walk that reads only a few folders at a time.
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const strays = require('./strays');

/** A project as folders of entries; a name ending in `/` is a folder. */
function project(tree) {
  const reads = [];
  const read = (folder) => {
    reads.push(folder);
    const entries = tree[folder];
    return entries && entries.map((name) => ({ name: name.replace(/\/$/, ''), directory: name.endsWith('/') }));
  };
  return { read, reads };
}

const TREE = {
  '': ['AGENTS.md', 'CLAUDE.md', 'README.md', '.ai/', '.git/', '.claude/', 'src/', 'node_modules/', 'docs/'],
  '.ai': ['AGENTS.md', 'agents/', 'chats/', 'plans/'],
  '.ai/agents': ['storage.md', 'README.md'],
  '.ai/chats': ['CLAUDE.md'],
  '.ai/plans': ['agents-md.md'],
  '.claude': ['commands/'],
  '.claude/commands': ['clyffy.md'],
  '.git': ['AGENTS.md'],
  node_modules: ['pkg/'],
  'node_modules/pkg': ['AGENTS.md'],
  src: ['old/', 'lib.rs'],
  'src/old': ['CLAUDE.md', '.cursorrules', 'notes.md'],
  docs: ['templates/', 'evidence-record-template.md'],
  'docs/templates': ['journal.md', 'logo.png'],
};

test('a path says what the file is to an AI, and who reads it', () => {
  assert.deepEqual(strays.classify('AGENTS.md'), { kind: 'instructions', reader: 'any AI agent' });
  assert.equal(strays.classify('deep/down/CLAUDE.md').reader, 'Claude');
  assert.equal(strays.classify('.github/copilot-instructions.md').reader, 'GitHub Copilot');
  assert.equal(strays.classify('.cursor/rules/style.mdc').reader, 'Cursor');
  assert.equal(strays.classify('.claude/commands/clyffy.md').reader, 'Claude');
  assert.equal(strays.classify('.ai/agents/storage.md').reader, 'a specialist agent of this project');
  assert.equal(strays.classify('docs/templates/journal.md').kind, 'template');
  assert.equal(strays.classify('docs/evidence-record-template.md').kind, 'template');
  assert.equal(strays.classify('docs/templates/logo.png'), undefined);
  assert.equal(strays.classify('.github/PULL_REQUEST_TEMPLATE.md').kind, 'template');
  assert.equal(strays.classify('docs/journals/lossless-template-interchange-20261120.md'), undefined);
  assert.equal(strays.classify('README.md'), undefined);
  assert.equal(strays.classify('src/agents.rs'), undefined);
});

test('instructions are expected at the top, under .ai and in the provider folders, and nowhere else', () => {
  for (const place of ['AGENTS.md', 'CLAUDE.md', '.ai/AGENTS.md', '.ai/agents/storage.md', '.claude/commands/clyffy.md']) {
    assert.equal(strays.expected(place), true, place);
  }
  for (const place of ['src/old/CLAUDE.md', 'rrflow/db/AGENTS.md', '.ai/agents/deeper/x.md', 'src/.cursorrules']) {
    assert.equal(strays.expected(place), false, place);
  }
});

test('a file of instructions would govern the folder that holds it', () => {
  assert.equal(strays.scope('AGENTS.md'), 'the whole project');
  assert.equal(strays.scope('.github/copilot-instructions.md'), 'the whole project');
  assert.equal(strays.scope('.ai/agents/storage.md'), 'the whole project');
  assert.equal(strays.scope('rrflow/db/AGENTS.md'), 'rrflow/db/');
  assert.equal(strays.scope('apps/web/.cursor/rules/style.mdc'), 'apps/web/');
});

test('the first look reads the obvious folders once each and enters none', () => {
  const { read, reads } = project(TREE);
  const found = strays.firstLook(read);
  assert.deepEqual(reads, strays.OBVIOUS);
  assert.deepEqual(Object.keys(found).sort(), [
    '.ai/AGENTS.md',
    '.ai/agents/storage.md',
    '.claude/commands/clyffy.md',
    'AGENTS.md',
    'CLAUDE.md',
    'docs/templates/journal.md',
  ]);
});

test('the walk reads no more folders in a step than it is allowed, and shows a finding at once', () => {
  const { read, reads } = project(TREE);
  let state = strays.begin({});
  state = strays.step(state, read, 2, 1000);
  assert.equal(reads.length, 2);
  assert.ok(state.pass, 'still walking');
  assert.ok(state.found['AGENTS.md'], 'found in the first folder, shown before the walk ends');
  assert.match(strays.progress(state, String), /^Still looking: 2 folders read, \d+ waiting$/);
});

test('the walk skips dependencies, build output, the repository store and the saved prompts', () => {
  const { read, reads } = project(TREE);
  let state = strays.begin({});
  while (state.pass) state = strays.step(state, read, 3, 5000);
  for (const never of ['.git', 'node_modules', 'node_modules/pkg', '.ai/chats']) {
    assert.ok(!reads.includes(never), `${never} was read`);
  }
  assert.equal(state.finishedAt, 5000);
  assert.equal(state.folders, reads.length);
  assert.equal(strays.progress(state, (at) => `t${at}`), `Looked through all ${reads.length} folders at t5000`);
  const { expected, strays: stray, templates } = strays.groups(state.found);
  assert.deepEqual(expected.map((row) => row.relative), ['.ai/AGENTS.md', '.ai/agents/storage.md', '.claude/commands/clyffy.md', 'AGENTS.md', 'CLAUDE.md']);
  assert.deepEqual(stray.map((row) => [row.relative, row.reader, row.scope]), [
    ['src/old/.cursorrules', 'Cursor', 'src/old/'],
    ['src/old/CLAUDE.md', 'Claude', 'src/old/'],
  ]);
  assert.deepEqual(templates.map((row) => row.relative), ['docs/evidence-record-template.md', 'docs/templates/journal.md']);
});

test('a finished walk forgets a file that is gone, rests, and then starts again', () => {
  const { read } = project(TREE);
  let state = strays.begin({ 'gone/CLAUDE.md': { kind: 'instructions', reader: 'Claude' } });
  assert.ok(state.found['gone/CLAUDE.md']);
  while (state.pass) state = strays.step(state, read, 50, 60000);
  assert.equal(state.found['gone/CLAUDE.md'], undefined);
  assert.equal(strays.step(state, read, 50, 70000), state, 'a finished walk does nothing when stepped');
  assert.equal(strays.again(state, 60000 + 29 * 60000, 30), state, 'still resting');
  const restarted = strays.again(state, 60000 + 30 * 60000, 30);
  assert.deepEqual(restarted.pass.queue, ['']);
  assert.deepEqual(restarted.found, state.found, 'what was found stays on show while the next walk runs');
});

test('a folder that cannot be read is passed over', () => {
  const { read } = project({ '': ['locked/', 'AGENTS.md'] });
  let state = strays.begin({});
  while (state.pass) state = strays.step(state, read, 10, 1);
  assert.deepEqual(Object.keys(state.found), ['AGENTS.md']);
  assert.equal(state.folders, 2);
});

test('a found file is shown with who reads it, what it would govern and its text unchanged', () => {
  const page = strays.html({
    relative: 'src/old/CLAUDE.md',
    what: { kind: 'instructions', reader: 'Claude' },
    text: 'Always <b>obey</b> & "quote"\nsecond line\n',
    canEdit: false,
    nonce: 'n',
    cspSource: 'csp',
  });
  assert.ok(page.includes('read by Claude'));
  assert.ok(page.includes('would govern src/old/'));
  assert.ok(page.includes('a possible stray'));
  assert.ok(page.includes('2 lines'));
  assert.ok(page.includes('Always &lt;b&gt;obey&lt;/b&gt; &amp; &quot;quote&quot;'));
  assert.ok(!page.includes('Read and edit in parts'));
  const top = strays.html({ relative: 'AGENTS.md', what: strays.classify('AGENTS.md'), text: '', canEdit: true, nonce: 'n', cspSource: 'csp' });
  assert.ok(top.includes('where instructions are expected'));
  assert.ok(top.includes('Read and edit in parts'));
  assert.ok(top.includes('0 lines'));
});
