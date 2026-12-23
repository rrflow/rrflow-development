'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const present = require('./present.js');
const model = require('./model.js');

const root = path.resolve(__dirname, '..', '..');

const PAGE = [
  '# Questions for the owner: a test',
  '',
  '## 1. <span><b>CONFLICT</b></span> Two rules <disagree>',
  '',
  '- The rule: [AGENTS.md](../../AGENTS.md).',
  '',
  '- **A. Keep the "first".**',
  '- **B. Keep the second.**',
  '',
  '**Your answer:** <span><b>waiting for your answer</b></span>',
  '',
  '## 2. <span><b>UNCLEAR</b></span> A phrase',
  '',
  '**Your answer:** <span><b>answered</b></span> (2026-12-22, asked directly).',
  '',
].join('\n');

const html = (relative, text) =>
  present.pageHtml({ relative, text, body: '<p>BODY</p>', nonce: 'n0nce', cspSource: 'vscode-resource:' });

test('a page is told apart by its folder', () => {
  assert.equal(present.kindOf('.ai/questions/2026-12-22-x.md'), 'questions');
  assert.equal(present.kindOf('.ai\\plans\\agents-md.md'), 'plan');
  assert.equal(present.kindOf('.ai/sessions/x.md'), 'session');
  assert.equal(present.kindOf('.ai/decisions/0001-x.md'), 'decision');
  assert.equal(present.kindOf('docs/README.md'), 'page');
});

test('a question page shows one card for each waiting question, with a button for each option', () => {
  const page = html('.ai/questions/2026-12-22-test.md', PAGE);
  assert.match(page, /1 waiting for your answer/);
  assert.equal((page.match(/<section class="card /g) || []).length, 1, 'the answered question has no card');
  assert.match(page, /data-item="1" data-answer="A\. Keep the &quot;first&quot;\."/);
  assert.match(page, /data-item="1" data-answer="B\. Keep the second\."/);
  assert.match(page, /data-own="1"/);
  assert.match(page, /data-open="\.\.\/\.\.\/AGENTS\.md"/);
  assert.match(page, /color:#d1242f/, 'a conflict is red');
  assert.match(page, /1\. Two rules<\/h3>/, 'a title is text');
  assert.doesNotMatch(page, /<disagree>/, 'markup in a title never reaches the page');
  assert.match(page, /<main><p>BODY<\/p><\/main>/);
});

test('the page allows only its own script', () => {
  const page = html('.ai/plans/x.md', '# A plan');
  assert.match(page, /script-src 'nonce-n0nce'/);
  assert.match(page, /default-src 'none'/);
  assert.match(page, /<script nonce="n0nce">/);
  assert.doesNotMatch(page, /class="bar"/, 'a plan has no questions to answer');
});

test('the count of what waits is over every question page', () => {
  assert.equal(present.waitingCount([PAGE, PAGE]), 2);
  const directory = path.join(root, '.ai/questions');
  const texts = fs
    .readdirSync(directory)
    .filter((name) => name.endsWith('.md'))
    .map((name) => fs.readFileSync(path.join(directory, name), 'utf8'));
  assert.ok(present.waitingCount(texts) >= 0);
  for (const name of fs.readdirSync(directory).filter((entry) => entry.endsWith('.md'))) {
    const text = fs.readFileSync(path.join(directory, name), 'utf8');
    assert.match(html(`.ai/questions/${name}`, text), /<main>/, name);
  }
});

test('a card has one frame and three variants: a choice, a plan to approve, something to remember', () => {
  const waiting = '<span><b>waiting for your answer</b></span>';
  const text = [
    '# Cards',
    '',
    '## 1. <span><b>UNCLEAR</b></span> Which name',
    '',
    '**In plain words.** Two names are possible.',
    '',
    '- **A. The short one**',
    '- **B. The long one**',
    '',
    `**Your answer:** ${waiting}`,
    '',
    '## 2. <span><b>PLAN</b></span> Write the other parts',
    '',
    '**In plain words.** Three steps, one at a time.',
    '',
    '1. Write the first part.',
    '2. Check it.',
    '',
    `**Your answer:** ${waiting}`,
    '',
    '## 3. <span><b>MEMORY</b></span> How pages open',
    '',
    '**Remember:** A page opens in a window of its own.',
    '',
    '**Why:** The owner said so.',
    '',
    `**Your answer:** ${waiting}`,
    '',
  ].join('\n');
  const { items } = model.parseQuestionPage(text);
  assert.deepEqual(items.map((item) => item.variant), ['choice', 'plan', 'memory']);
  assert.deepEqual(items[0].options.map((option) => option.text), ['The short one', 'The long one']);
  assert.deepEqual(items[1].steps, ['Write the first part.', 'Check it.']);
  assert.deepEqual(items[1].options.map((option) => `${option.letter}. ${option.text}`), [
    'A. Go ahead',
    'B. Change something first',
    'C. Not now',
  ]);
  assert.equal(items[2].remember, 'A page opens in a window of its own.');
  assert.equal(items[2].why, 'The owner said so.');

  const [choice, plan, memory] = items.map(present.card);
  for (const html of [choice, plan, memory]) {
    assert.match(html, /<section class="card (choice|plan|memory)"/);
    assert.match(html, /Say it in my own words/);
  }
  assert.match(choice, /Nothing says which/);
  assert.match(plan, /A plan to approve[\s\S]*<ol class="steps"><li>Write the first part\.<\/li>/);
  assert.match(plan, /class="first" data-item="2" data-answer="A\. Go ahead"/);
  assert.match(memory, /Something to remember[\s\S]*<blockquote class="remember">A page opens/);

  // A variant's own choice is recorded like any other answer.
  const answered = model.answerItem(text, 3, 'A. Keep it', '2026-12-23', 'asked as a choice');
  const after = model.parseQuestionPage(answered).items;
  assert.equal(after[2].waiting, false);
  assert.match(after[2].answer, /Keep it/);
  assert.equal(after[1].waiting, true);
});
