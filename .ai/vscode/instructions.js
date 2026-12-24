// A page of instructions (an AGENTS.md, a plan, a draft) read as groups of
// short entries, each one editable, with what a machine can say about it:
// its length against the limit and whether each link leads somewhere.
// Pure: text in, a model or HTML out. Tested by instructions.test.js.
'use strict';

function escape(text) {
  return String(text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

/** A line without the quote mark a block quote puts before it. */
function unquoted(line) {
  return line.replace(/^>\s?/, '');
}

/**
 * The page as groups of entries. A group starts at a heading. An entry is one
 * list item with its continuation lines, or one paragraph. Each entry keeps
 * the lines it came from, so an edit replaces exactly those lines.
 */
function parse(text) {
  const lines = text.split(/\r?\n/);
  if (lines.at(-1) === '') lines.pop();
  const page = { title: '', groups: [], lines: lines.length };
  let group = null;
  let entry = null;
  let fenced = false;
  const open = (heading) => {
    group = { heading, entries: [] };
    page.groups.push(group);
  };
  lines.forEach((raw, index) => {
    const line = unquoted(raw);
    if (line.startsWith('```')) fenced = !fenced;
    const heading = !fenced && /^(#{1,4})\s+(.*)$/.exec(line);
    if (heading) {
      entry = null;
      if (heading[1].length === 1 && !page.title) page.title = heading[2];
      else open(heading[2]);
      return;
    }
    if (!fenced && (line.trim() === '' || /^-{3,}$/.test(line.trim()))) {
      entry = null;
      return;
    }
    const item = !fenced && /^(- |\d+\. )/.test(line);
    if (!entry || item) {
      if (!group) open('');
      entry = { start: index, end: index, kind: item ? 'item' : 'text', raw: raw };
      group.entries.push(entry);
    } else {
      entry.end = index;
      entry.raw += `\n${raw}`;
    }
  });
  return page;
}

/** Every link of an entry that is a path, not a web address. */
function links(raw) {
  const found = [];
  const pattern = /\[([^\]]+)\]\(([^)\s]+)\)/g;
  let match;
  while ((match = pattern.exec(raw))) {
    if (!/^[a-z][a-z0-9+.-]*:/i.test(match[2])) found.push({ label: match[1], target: match[2] });
  }
  return found;
}

/** An entry as a person reads it: bold, code and links, nothing else. */
function inline(raw, broken) {
  const text = raw
    .split(/\r?\n/)
    .map((line) => unquoted(line).trim())
    .join(' ')
    .replace(/^(- |\d+\. )/, '');
  return escape(text)
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (whole, label, target) => {
      const missing = broken.has(target.replace(/&amp;/g, '&'));
      return `<a href="#" class="${missing ? 'broken' : 'link'}" data-open="${target}" title="${target}${missing ? ' (this link leads nowhere)' : ''}">${label}</a>`;
    })
    .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
    .replace(/`([^`]+)`/g, '<code>$1</code>');
}

/**
 * The page with lines `start` to `end` replaced. Refused when those lines are
 * no longer what the reader saw, or when the new text is empty.
 */
function applyEdit(text, start, end, was, replacement) {
  const newline = text.includes('\r\n') ? '\r\n' : '\n';
  const lines = text.split(/\r?\n/);
  const now = lines.slice(start, end + 1).join('\n');
  if (now !== String(was).replace(/\r\n/g, '\n')) {
    throw new Error('the page changed since you opened it; it has been reloaded, so try again');
  }
  const next = String(replacement).replace(/\r\n/g, '\n').replace(/\s+$/, '');
  if (!next.trim()) throw new Error('an empty entry is not saved; say what should stand there');
  lines.splice(start, end - start + 1, ...next.split('\n'));
  return lines.join(newline);
}

/** One saved edit, as it is recorded for the session that reads it. */
function editRecord({ stamp, relative, heading, was, now }) {
  const quote = (value) =>
    value
      .split(/\r?\n/)
      .map((line) => `    ${line}`)
      .join('\n');
  return `### ${stamp} edited ${relative}\n\nUnder "${heading || 'the top of the page'}".\n\nWas:\n\n${quote(was)}\n\nNow:\n\n${quote(now)}\n\n`;
}

/** What the length of the page means, for a file that has a limit. */
function lengthState(lines, limit) {
  if (!limit) return { text: `${lines} lines`, level: 'plain' };
  if (lines > limit.most) return { text: `${lines} lines: ${lines - limit.most} over the limit of ${limit.most}`, level: 'bad' };
  if (limit.least && lines < limit.least) return { text: `${lines} lines: under the ${limit.least} to ${limit.most} it should have`, level: 'warn' };
  return { text: `${lines} lines: within its limit of ${limit.most}`, level: 'good' };
}

/**
 * The page a person reads and edits. `missing` lists the link targets that
 * lead nowhere; `limit` is `{ least, most }` lines, or nothing.
 */
function html({ relative, text, nonce, cspSource, missing = [], limit, edits = 0 }) {
  const page = parse(text);
  const broken = new Set(missing);
  const length = lengthState(page.lines, limit);
  const groups = page.groups
    .filter((group) => group.entries.length)
    .map((group) => {
      const entries = group.entries
        .map(
          (entry) => `<div class="entry ${entry.kind}" data-start="${entry.start}" data-end="${entry.end}">
<div class="read"><span class="text">${inline(entry.raw, broken)}</span><button class="edit" title="Change this entry">Edit</button></div>
<div class="write" hidden><textarea spellcheck="true">${escape(entry.raw)}</textarea><div class="row"><button class="save">Save</button><button class="cancel">Cancel</button></div></div>
</div>`,
        )
        .join('\n');
      return `<section class="card"><h3>${escape(group.heading || 'At the top')}</h3>${entries}</section>`;
    })
    .join('\n');
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
<title>${escape(relative)}</title>
<style>
body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 0 20px 40px; line-height: 1.5; max-width: 1000px; }
h1 { font-size: 18px; margin: 14px 0 2px; }
.path { color: var(--vscode-descriptionForeground); font-size: 12px; margin: 0 0 8px; }
.facts { position: sticky; top: 0; z-index: 2; background: var(--vscode-editor-background); border-bottom: 1px solid var(--vscode-panel-border); padding: 8px 0; display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
.fact { font-size: 12px; padding: 2px 8px; border-radius: 10px; border: 1px solid var(--vscode-panel-border); }
.good { color: #1a7f37; } .warn { color: #bc4c00; } .bad { color: #d1242f; }
.card { border-left: 4px solid var(--vscode-textLink-foreground); padding: 6px 12px; margin: 12px 0; background: var(--vscode-editorWidget-background); }
.card h3 { font-size: 13px; margin: 0 0 6px; text-transform: uppercase; letter-spacing: .04em; }
.entry { padding: 4px 0; border-top: 1px solid var(--vscode-panel-border); }
.entry:first-of-type { border-top: 0; }
.read { display: flex; gap: 10px; align-items: flex-start; justify-content: space-between; }
.item .text::before { content: "• "; }
a.link { color: var(--vscode-textLink-foreground); }
a.broken { color: #d1242f; text-decoration: line-through; }
textarea { width: 100%; min-height: 70px; box-sizing: border-box; font-family: var(--vscode-editor-font-family); color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border); padding: 6px; }
.row { display: flex; gap: 6px; margin-top: 4px; }
button { color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); border: 0; padding: 4px 10px; cursor: pointer; font: inherit; border-radius: 2px; }
button.save, button.send { color: var(--vscode-button-foreground); background: var(--vscode-button-background); }
button.edit { visibility: hidden; flex: none; }
.entry:hover button.edit, button.edit:focus { visibility: visible; }
code { font-family: var(--vscode-editor-font-family); }
</style>
</head>
<body>
<h1>${escape(page.title || relative)}</h1>
<p class="path"><a href="#" class="link" data-open-self="1">${escape(relative)}</a> · hover an entry and press Edit to change it</p>
<div class="facts">
<span class="fact ${length.level}">${escape(length.text)}</span>
<span class="fact ${broken.size ? 'bad' : 'good'}">${broken.size ? `${broken.size} link(s) lead nowhere` : 'every link leads somewhere'}</span>
<span class="fact">${edits} change(s) saved here</span>
<button class="send" data-send="1"${edits ? '' : ' disabled'}>Send my changes to the AI</button>
</div>
${groups}
<script nonce="${nonce}">
const editor = acquireVsCodeApi();
document.addEventListener('click', (event) => {
  const target = event.target.closest('button, a');
  if (!target) return;
  const entry = target.closest('.entry');
  if (target.classList.contains('edit')) {
    entry.querySelector('.read').hidden = true;
    entry.querySelector('.write').hidden = false;
    entry.querySelector('textarea').focus();
  } else if (target.classList.contains('cancel')) {
    entry.querySelector('textarea').value = entry.querySelector('textarea').defaultValue;
    entry.querySelector('.write').hidden = true;
    entry.querySelector('.read').hidden = false;
  } else if (target.classList.contains('save')) {
    const area = entry.querySelector('textarea');
    editor.postMessage({ type: 'saveEntry', start: Number(entry.dataset.start), end: Number(entry.dataset.end), was: area.defaultValue, text: area.value });
  } else if (target.dataset.send) {
    editor.postMessage({ type: 'send' });
  } else if (target.dataset.openSelf) {
    event.preventDefault();
    editor.postMessage({ type: 'openSelf' });
  } else if (target.dataset.open) {
    event.preventDefault();
    editor.postMessage({ type: 'open', target: target.dataset.open });
  }
});
</script>
</body>
</html>`;
}

module.exports = { parse, links, inline, applyEdit, editRecord, lengthState, html };
