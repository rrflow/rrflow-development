// The page shown when a plan or a question page is presented: the page's own
// rendering, with a bar that says what is waiting and a button for every
// option of every waiting question. Pure: text in, HTML out.
'use strict';

const model = require('./model.js');

const COLOURS = {
  CONFLICT: '#d1242f',
  OVERLAP: '#bc4c00',
  UNCLEAR: '#0969da',
  PLAN: '#8250df',
  MEMORY: '#9a6700',
  SETTING: '#1b7c83',
  DONE: '#1a7f37',
};

function escape(text) {
  return String(text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

/** What kind of page a path under `.ai/` is. */
function kindOf(relative) {
  const normal = relative.replaceAll('\\', '/');
  if (normal.includes('.ai/questions/')) return 'questions';
  if (normal.includes('.ai/plans/')) return 'plan';
  if (normal.includes('.ai/sessions/')) return 'session';
  if (normal.includes('.ai/decisions/')) return 'decision';
  if (normal.includes('.ai/agents/')) return 'agent';
  return 'page';
}

/** What only one variant of card shows, between its title and its choices. */
const BODIES = {
  choice: () => '',
  setting: (item) =>
    item.options.length
      ? `<p class="why">Switches <code>${escape(item.setting)}</code> for you, in the editor's own settings.</p>`
      : `<p class="why"><code>${escape(item.setting)}</code> is not a setting of this plugin, so it cannot be switched from here.</p>`,
  plan: (item) =>
    item.steps.length
      ? `<ol class="steps">${item.steps.map((step) => `<li>${escape(step)}</li>`).join('')}</ol>`
      : '',
  memory: (item) =>
    `${item.remember ? `<blockquote class="remember">${escape(item.remember)}</blockquote>` : ''}${
      item.why ? `<p class="why"><b>Why:</b> ${escape(item.why)}</p>` : ''
    }`,
};

/** A short list under a small heading, or nothing. */
function listOf(heading, entries) {
  return entries.length
    ? `<p class="why"><b>${escape(heading)}</b></p><ul class="steps">${entries.map((entry) => `<li>${escape(entry)}</li>`).join('')}</ul>`
    : '';
}

/** The card of a record of work: what was shown, what is open, and copying. */
function doneCardHtml(done) {
  const colour = COLOURS.DONE;
  const files = done.files
    .map((file) => `<a href="#" data-open-repo="${escape(file)}" title="${escape(file)}">${escape(file.split('/').pop())}</a>`)
    .join(' · ');
  const copies = done.sections
    .map((heading) => `<button data-copy-section="${escape(heading)}">Copy: ${escape(heading)}</button>`)
    .join('');
  return `<header class="bar"><section class="card done" style="border-left-color:${colour}">
<p class="kind" style="color:${colour}">${escape(done.label)}</p>
<h3>${escape(done.title)}</h3>
${listOf('Shown to work', done.proven)}
${listOf('Not shown to work', done.notProven)}
${listOf('Still open', done.open)}
${files ? `<p class="files"><b>${done.files.length} files that matter:</b> ${files}</p>` : ''}
<div class="options row"><button class="first" data-copy-files="1">Copy the list of files</button><button data-copy-all="1">Copy everything</button>${copies}</div>
</section></header>`;
}

/** One card: the same frame for every variant, with the variant's own body. */
function card(item) {
  const colour = COLOURS[item.mark] || '#57606a';
  const options = item.options
    .map(
      (option, index) =>
        `<button${index === 0 && item.variant !== 'choice' ? ' class="first"' : ''} data-item="${item.number}" data-answer="${escape(`${option.letter}. ${option.text}`)}" title="${escape(option.text)}"><b>${escape(option.letter)}</b> ${escape(option.text)}</button>`,
    )
    .join('');
  const files = item.files
    .map(
      (file) =>
        `<a href="#" data-open="${escape(file.target)}" title="${escape(file.target)}">${escape(file.label)}</a>`,
    )
    .join(' · ');
  return `<section class="card ${escape(item.variant)}" style="border-left-color:${colour}">
<p class="kind" style="color:${colour}">${escape(item.label || item.mark)}</p>
<h3>${item.number}. ${escape(item.title)}</h3>
${item.summary ? `<p class="summary">${escape(item.summary)}</p>` : ''}
${(BODIES[item.variant] || BODIES.choice)(item)}
${files ? `<p class="files">${files}</p>` : ''}
<div class="options">${options}<button class="own" data-item="${item.number}" data-own="1">Say it in my own words…</button></div>
</section>`;
}

/** The waiting cards of a page, as the bar above it. */
function answerBar(page) {
  const waiting = page.items.filter((item) => item.waiting);
  if (waiting.length === 0) return '';
  return `<header class="bar"><h2>${waiting.length} waiting for your answer</h2>${waiting.map(card).join('\n')}</header>`;
}

/**
 * The whole page. `body` is the Markdown already rendered to HTML by the
 * editor; `nonce` is the one value the page's script may carry.
 */
function pageHtml({ relative, text, body, nonce, cspSource, settings }) {
  const kind = kindOf(relative);
  // A card may sit on any page: a plan can carry its own approval.
  const page = model.parseQuestionPage(text, settings);
  const done = kind === 'session' ? doneCardHtml(model.doneCard(text)) : '';
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}'; img-src ${cspSource} data:;">
<title>${escape(relative)}</title>
<style>
body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 0 20px 40px; line-height: 1.5; max-width: 1100px; }
.path { color: var(--vscode-descriptionForeground); font-size: 12px; margin: 10px 0 0; }
.path a { color: var(--vscode-textLink-foreground); }
.bar { position: sticky; top: 0; z-index: 2; background: var(--vscode-editor-background); border-bottom: 1px solid var(--vscode-panel-border); padding: 8px 0 12px; margin-bottom: 12px; max-height: 55vh; overflow: auto; }
.bar h2 { font-size: 14px; margin: 0 0 8px; }
.card { border-left: 4px solid; padding: 6px 12px; margin: 8px 0; background: var(--vscode-editorWidget-background); }
.card h3 { font-size: 13px; margin: 0 0 4px; }
.kind { font-size: 11px; font-weight: 700; letter-spacing: .04em; text-transform: uppercase; margin: 0; }
.summary { margin: 0 0 6px; }
.steps { margin: 0 0 6px; padding-left: 22px; }
.remember { margin: 0 0 6px; padding: 4px 10px; border-left: 3px solid var(--vscode-textBlockQuote-border); background: var(--vscode-textBlockQuote-background); }
.why { font-size: 12px; margin: 0 0 6px; }
button.first { color: var(--vscode-button-foreground); background: var(--vscode-button-background); }
.files { font-size: 12px; margin: 0 0 6px; }
.options { display: flex; flex-direction: column; gap: 4px; }
.options.row { flex-direction: row; flex-wrap: wrap; }
button { text-align: left; color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); border: 0; padding: 5px 10px; cursor: pointer; font: inherit; border-radius: 2px; }
button:hover { background: var(--vscode-button-secondaryHoverBackground); }
button.own { background: transparent; color: var(--vscode-textLink-foreground); align-self: flex-start; }
table { border-collapse: collapse; } td, th { border: 1px solid var(--vscode-panel-border); padding: 4px 8px; vertical-align: top; }
code { font-family: var(--vscode-editor-font-family); }
</style>
</head>
<body>
<p class="path">${escape(kind)} · <a href="#" data-open-self="1">${escape(relative)}</a> · <a href="#" data-copy-path="1">copy path</a> · <a href="#" data-edit="1">read and edit entry by entry</a></p>
${done}${answerBar(page)}
<main>${body}</main>
<script nonce="${nonce}">
const editor = acquireVsCodeApi();
document.addEventListener('click', (event) => {
  const target = event.target.closest('button, a');
  if (!target) return;
  const data = target.dataset;
  if (data.answer) editor.postMessage({ type: 'answer', item: Number(data.item), answer: data.answer });
  else if (data.own) editor.postMessage({ type: 'own', item: Number(data.item) });
  else if (data.open) { event.preventDefault(); editor.postMessage({ type: 'open', target: data.open }); }
  else if (data.openRepo) { event.preventDefault(); editor.postMessage({ type: 'openRepo', target: data.openRepo }); }
  else if (data.copyFiles) editor.postMessage({ type: 'copyFiles' });
  else if (data.copyAll) editor.postMessage({ type: 'copyAll' });
  else if (data.copySection) editor.postMessage({ type: 'copySection', heading: data.copySection });
  else if (data.openSelf) { event.preventDefault(); editor.postMessage({ type: 'openSelf' }); }
  else if (data.edit) { event.preventDefault(); editor.postMessage({ type: 'edit' }); }
  else if (data.copyPath) { event.preventDefault(); editor.postMessage({ type: 'copyPath' }); }
  else if (target.tagName === 'A' && target.getAttribute('href') && !/^[a-z]+:/i.test(target.getAttribute('href')) && !target.getAttribute('href').startsWith('#')) {
    event.preventDefault();
    editor.postMessage({ type: 'open', target: target.getAttribute('href') });
  }
});
</script>
</body>
</html>`;
}

/** How many questions wait, over a set of question pages' texts. */
function waitingCount(texts) {
  return texts.reduce(
    (count, text) => count + model.parseQuestionPage(text).items.filter((item) => item.waiting).length,
    0,
  );
}

module.exports = { kindOf, card, doneCardHtml, answerBar, pageHtml, waitingCount };
