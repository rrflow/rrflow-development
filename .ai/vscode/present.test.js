'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const present = require('./present.js');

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
  assert.equal((page.match(/class="card"/g) || []).length, 1, 'the answered question has no card');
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
