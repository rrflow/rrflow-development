// The page shown when a plan or a question page is presented: the page's own
// rendering, with a bar that says what is waiting and a button for every
// option of every waiting question. Pure: text in, HTML out.
'use strict';

const model = require('./model.js');

const COLOURS = { CONFLICT: '#d1242f', OVERLAP: '#bc4c00', UNCLEAR: '#0969da' };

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

/** The waiting questions of a page, as the bar above it. */
function answerBar(page) {
  const waiting = page.items.filter((item) => item.waiting);
  if (waiting.length === 0) return '';
  const cards = waiting
    .map((item) => {
      const colour = COLOURS[item.mark] || '#57606a';
      const options = item.options
        .map(
          (option) =>
            `<button data-item="${item.number}" data-answer="${escape(`${option.letter}. ${option.text}`)}" title="${escape(option.text)}"><b>${escape(option.letter)}</b> ${escape(option.text)}</button>`,
        )
        .join('');
      const files = item.files
        .map(
          (file) =>
            `<a href="#" data-open="${escape(file.target)}" title="${escape(file.target)}">${escape(file.label)}</a>`,
        )
        .join(' · ');
      return `<section class="card" style="border-left-color:${colour}">
<h3><span class="mark" style="color:${colour}">${escape(item.mark)}</span> ${item.number}. ${escape(item.title)}</h3>
${files ? `<p class="files">${files}</p>` : ''}
<div class="options">${options}<button class="own" data-item="${item.number}" data-own="1">Type my own answer…</button></div>
</section>`;
    })
    .join('\n');
  return `<header class="bar"><h2>${waiting.length} waiting for your answer</h2>${cards}</header>`;
}

/**
 * The whole page. `body` is the Markdown already rendered to HTML by the
 * editor; `nonce` is the one value the page's script may carry.
 */
function pageHtml({ relative, text, body, nonce, cspSource }) {
  const kind = kindOf(relative);
  const page = kind === 'questions' ? model.parseQuestionPage(text) : { items: [] };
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
.mark { font-weight: 700; letter-spacing: .04em; }
.files { font-size: 12px; margin: 0 0 6px; }
.options { display: flex; flex-direction: column; gap: 4px; }
button { text-align: left; color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); border: 0; padding: 5px 10px; cursor: pointer; font: inherit; border-radius: 2px; }
button:hover { background: var(--vscode-button-secondaryHoverBackground); }
button.own { color: var(--vscode-button-foreground); background: var(--vscode-button-background); align-self: flex-start; }
table { border-collapse: collapse; } td, th { border: 1px solid var(--vscode-panel-border); padding: 4px 8px; vertical-align: top; }
code { font-family: var(--vscode-editor-font-family); }
</style>
</head>
<body>
<p class="path">${escape(kind)} · <a href="#" data-open-self="1">${escape(relative)}</a> · <a href="#" data-copy-path="1">copy path</a></p>
${answerBar(page)}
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
  else if (data.openSelf) { event.preventDefault(); editor.postMessage({ type: 'openSelf' }); }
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

module.exports = { kindOf, answerBar, pageHtml, waitingCount };
