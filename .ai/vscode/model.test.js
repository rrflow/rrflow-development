// Run with: node --test .ai/vscode
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const model = require('./model.js');

const root = path.resolve(__dirname, '..', '..');
const read = (relative) => fs.readFileSync(path.join(root, relative), 'utf8');

const PAGE = [
  '# Questions for the owner: a test',
  '',
  '| # | Mark | In one line | State |',
  '|---|---|---|---|',
  '| 1 | <span style="color:#d1242f"><b>CONFLICT</b></span> | Two rules | <span><b>waiting for your answer</b></span> |',
  '| 2 | <span><b>UNCLEAR</b></span> | A phrase | <span><b>waiting for your answer</b></span> |',
  '',
  '## 1. <span style="color:#d1242f"><b>CONFLICT</b></span> Two rules disagree',
  '',
  '**The files**',
  '',
  '- The rule: [AGENTS.md](../../AGENTS.md), line 215.',
  '- Elsewhere: [the site](https://example.com/page).',
  '',
  '**The options**',
  '',
  '- **A. Keep the first.** It is older.',
  '- **B. Keep the second.**',
  '',
  '**Your answer:** <span><b>waiting for your answer</b></span>',
  '',
  '## 2. <span><b>UNCLEAR</b></span> A phrase',
  '',
  '**Your answer:** <span><b>waiting for your answer</b></span>',
  '',
].join('\n');

test('a question page gives its items, marks, files and options', () => {
  const page = model.parseQuestionPage(PAGE);
  assert.equal(page.title, 'Questions for the owner: a test');
  assert.equal(page.items.length, 2);
  const [first, second] = page.items;
  assert.deepEqual(
    [first.number, first.mark, first.title, first.waiting],
    [1, 'CONFLICT', 'Two rules disagree', true],
  );
  assert.deepEqual(first.files, [{ label: 'AGENTS.md', target: '../../AGENTS.md' }]);
  assert.deepEqual(
    first.options.map((option) => option.letter),
    ['A', 'B'],
  );
  assert.equal(first.options[0].text, 'Keep the first. It is older.');
  assert.deepEqual([second.mark, second.options.length], ['UNCLEAR', 0]);
});

test('answering one item changes its answer and its row, and nothing else', () => {
  const answered = model.answerItem(PAGE, 1, 'A, keep  the first', '2026-12-22', 'asked as a choice');
  const page = model.parseQuestionPage(answered);
  assert.equal(page.items[0].waiting, false);
  assert.match(page.items[0].answer, /^A, keep the first \(2026-12-22, asked as a choice\)\.$/);
  assert.equal(page.items[1].waiting, true);
  const before = PAGE.split('\n');
  const after = answered.split('\n');
  assert.equal(after.length, before.length);
  const changed = after.filter((line, index) => line !== before[index]);
  assert.equal(changed.length, 2, 'the answer line and the summary row');
  assert.match(after[4], /answered 2026-12-22/);
  assert.match(after[5], /waiting for your answer/);
});

test('an answered item, a missing item and an empty answer are refused', () => {
  const answered = model.answerItem(PAGE, 2, 'it means the last three', '2026-12-22', 'asked directly');
  assert.throws(() => model.answerItem(answered, 2, 'again', '2026-12-22', 'asked directly'), /already answered/);
  assert.throws(() => model.answerItem(PAGE, 9, 'x', '2026-12-22', 'asked directly'), /no item 9/);
  assert.throws(() => model.answerItem(PAGE, 1, '   ', '2026-12-22', 'asked directly'), /has words/);
});

test('a page of one question without numbered headings is one item', () => {
  const page = model.parseQuestionPage(
    [
      '# Question for the owner: one thing',
      '<span><b>UNCLEAR</b></span> something',
      '- [a file](../x.md)',
      '- **A. First.**',
      '- **B. Second.**',
      '**Your answer:** <span><b>waiting for your answer</b></span>',
    ].join('\n'),
  );
  assert.equal(page.items.length, 1);
  assert.deepEqual(
    [page.items[0].mark, page.items[0].options.length, page.items[0].waiting],
    ['UNCLEAR', 2, true],
  );
});

test('a session record gives its sections and the files its tables name', () => {
  const session = model.parseSession(
    [
      '# 2026-12-22: a test',
      '## Asked',
      '- "do it"',
      '## Changed',
      '| Pull request | State | What | Files that matter |',
      '|---|---|---|---|',
      '| engine 1 | merged | A thing | `rrflow/kv/src/a.rs`, `plan.rs` |',
      '| engine 2 | open | Another | `rrflow/kv/src/a.rs`, `rrd/engine/src/b.rs` |',
      '## Open',
      '- nothing',
    ].join('\n'),
  );
  assert.equal(session.title, '2026-12-22: a test');
  assert.deepEqual(
    session.sections.map((section) => section.heading),
    ['Asked', 'Changed', 'Open'],
  );
  assert.deepEqual(session.files, ['rrflow/kv/src/a.rs', 'plan.rs', 'rrd/engine/src/b.rs']);
});

test('the files of this repository are read as the extension expects', () => {
  const questions = fs
    .readdirSync(path.join(root, '.ai/questions'))
    .filter((name) => name.endsWith('.md'));
  assert.ok(questions.length >= 4);
  for (const name of questions) {
    const page = model.parseQuestionPage(read(`.ai/questions/${name}`));
    assert.ok(page.title, name);
    assert.ok(page.items.length >= 1, `${name} has an item`);
    for (const item of page.items) {
      assert.ok(item.answerLine >= 0, `${name} item ${item.number} has an answer line`);
      for (const file of item.files) {
        const target = path.resolve(root, '.ai/questions', file.target);
        assert.ok(fs.existsSync(target), `${name} item ${item.number}: ${file.target} exists`);
      }
    }
  }
  for (const name of fs.readdirSync(path.join(root, '.ai/sessions'))) {
    const session = model.parseSession(read(`.ai/sessions/${name}`));
    assert.ok(session.sections.some((section) => section.heading === 'Asked'), name);
    assert.ok(session.files.length > 0, `${name} names files`);
  }
  const decisions = model.listDecisions(read('.ai/decisions/README.md'));
  assert.ok(decisions.length >= 9);
  for (const decision of decisions) {
    assert.ok(fs.existsSync(path.join(root, '.ai/decisions', decision.file)), decision.file);
  }
});

test('the pattern file is read, and each boundary is held against it', () => {
  const pattern = model.parsePattern(
    [
      '# a comment',
      'version = 1',
      '[fixed]',
      'required = ["README.md", "boundary.md", "status.md"]',
      'optional = ["research", "notes"]',
      '[meaning]',
      '"README.md" = "what it is"',
      '[boundaries.alpha]',
      'code = "rrflow/alpha"',
      'component = "rrflowAlpha"',
      'extra = ["benchmarks"]',
      '[boundaries.beta]',
      'code = "rrflow/beta"',
    ].join('\n'),
  );
  assert.equal(pattern.version, 1);
  assert.deepEqual(pattern.fixed.required, ['README.md', 'boundary.md', 'status.md']);
  assert.equal(pattern.meaning['README.md'], 'what it is');
  const folders = {
    alpha: ['README.md', 'boundary.md', 'status.md', 'research', 'benchmarks', 'stray.txt'],
    beta: ['README.md'],
  };
  const [alpha, beta] = model.boundaryStates(pattern, (name) => folders[name]);
  assert.deepEqual([alpha.component, alpha.code], ['rrflowAlpha', 'rrflow/alpha']);
  assert.ok(alpha.required.every((item) => item.present));
  assert.deepEqual([alpha.optional, alpha.extra, alpha.undeclared], [['research'], ['benchmarks'], ['stray.txt']]);
  assert.deepEqual(
    beta.required.filter((item) => !item.present).map((item) => item.file),
    ['boundary.md', 'status.md'],
  );
  assert.throws(() => model.parsePattern('not a line'), /cannot read/);
});

test('the pattern of this repository is read, and its boundaries are whole', () => {
  const pattern = model.parsePattern(read('.ai/docs/pattern.toml'));
  const states = model.boundaryStates(pattern, (name) =>
    fs.readdirSync(path.join(root, '.ai/docs', name)),
  );
  assert.ok(states.length >= 2);
  for (const state of states) {
    assert.ok(state.required.every((item) => item.present), `${state.name} has its fixed files`);
    assert.deepEqual(state.undeclared, [], `${state.name} holds nothing undeclared`);
    assert.ok(fs.existsSync(path.join(root, state.code)), `${state.name}: ${state.code} exists`);
  }
});
