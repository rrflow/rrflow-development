// The code of one boundary, shown to a person who does not read code: its
// folders and files with what each says it is for, and inside a file its
// parts in plain words, with the real lines one click away.
// Pure: text and lists in, a model or HTML out. Tested by code.test.js.
'use strict';

const icons = require('./icons.js');

function escape(text) {
  return String(text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

/** Comment markup taken out of a sentence written for a programmer. */
function plain(text) {
  return text
    .replace(/\[`([^`\]]+)`\](\([^)]*\))?/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/`/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** The first sentence of a run of comment lines. */
function firstSentence(lines) {
  const paragraph = [];
  for (const line of lines) {
    if (line.trim() === '') {
      if (paragraph.length) break;
      continue;
    }
    paragraph.push(line.trim());
  }
  const text = plain(paragraph.join(' '));
  const end = /^(.+?[.!?])(\s|$)/.exec(text);
  return end ? end[1] : text;
}

/** What a file says it is for: the first sentence of its opening comment. */
function describe(name, head) {
  const lines = head.split(/\r?\n/);
  if (name.endsWith('.rs')) {
    const doc = [];
    for (const line of lines) {
      if (line.startsWith('//!')) doc.push(line.slice(3));
      else if (doc.length || line.trim() !== '') break;
    }
    return firstSentence(doc);
  }
  if (name.endsWith('.md')) {
    const body = lines.filter((line) => line.trim() && !line.startsWith('#') && !line.startsWith('**'));
    return firstSentence(body.slice(0, 4));
  }
  if (name === 'Cargo.toml') return 'What this part is called, and what it is built from.';
  return '';
}

/** Which icon and which plain word a file gets. */
function fileKind(relative) {
  const name = relative.split('/').pop();
  if (name === 'Cargo.toml' || name.endsWith('.toml') || name.endsWith('.json')) return { icon: 'settings', word: 'settings' };
  if (name === 'lib.rs' || name === 'main.rs') return { icon: 'entry', word: 'the way in' };
  if (/(^|\/)(tests|fuzz|benches)\//.test(relative) || name === 'tests.rs' || name.endsWith('_tests.rs')) return { icon: 'test', word: 'tests' };
  if (name.endsWith('.rs')) return { icon: 'code', word: 'code' };
  if (name.endsWith('.md')) return { icon: 'page', word: 'a page' };
  return { icon: 'file', word: 'a file' };
}

const PARTS = [
  [/^(pub(?:\([a-z: ]+\))?\s+)?(?:async\s+)?(?:const\s+)?(?:unsafe\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/, 'function', 'does something'],
  [/^(pub(?:\([a-z: ]+\))?\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)/, 'shape', 'a record with named parts'],
  [/^(pub(?:\([a-z: ]+\))?\s+)?enum\s+([A-Za-z_][A-Za-z0-9_]*)/, 'choice', 'one of several named cases'],
  [/^(pub(?:\([a-z: ]+\))?\s+)?trait\s+([A-Za-z_][A-Za-z0-9_]*)/, 'contract', 'a promise other code keeps'],
  [/^(pub(?:\([a-z: ]+\))?\s+)?(?:const|static)\s+([A-Z_][A-Z0-9_]*)/, 'constant', 'a fixed value'],
  [/^(pub(?:\([a-z: ]+\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)/, 'part', 'a named part of this file'],
];

/**
 * The parts of a Rust file, in order: what kind each is, its name, what its
 * own comment says, whether other code may use it, and the lines it covers.
 * Read by line, not compiled: a part is found where its line begins.
 */
function outline(source) {
  const lines = source.split(/\r?\n/);
  const parts = [];
  let tests = 0;
  let owner = null;
  lines.forEach((raw, index) => {
    if (raw.trim() === '#[test]' || raw.trim().startsWith('#[tokio::test')) tests += 1;
    const indent = raw.length - raw.trimStart().length;
    const line = raw.trimStart();
    if (indent === 0) {
      const impl = /^impl(?:<[^>]*>)?\s+(?:([A-Za-z_:][A-Za-z0-9_:<>, ]*?)\s+for\s+)?([A-Za-z_][A-Za-z0-9_]*)/.exec(line);
      owner = impl ? impl[2] : line.startsWith('}') ? null : owner;
      if (impl) return;
    }
    if (indent > 4 || (indent > 0 && !owner)) return;
    for (const [pattern, kind, word] of PARTS) {
      const match = pattern.exec(line);
      if (!match) continue;
      if (indent > 0 && kind !== 'function') break;
      const doc = [];
      for (let above = index - 1; above >= 0; above -= 1) {
        const text = lines[above].trim();
        if (text.startsWith('///')) doc.unshift(text.slice(3));
        else if (!text.startsWith('#[')) break;
      }
      parts.push({
        kind,
        word,
        name: indent > 0 && owner ? `${owner}.${match[2]}` : match[2],
        says: firstSentence(doc),
        open: Boolean(match[1]) && match[1].trim() === 'pub',
        line: index + 1,
      });
      break;
    }
  });
  parts.forEach((part, index) => {
    const next = parts[index + 1];
    let end = (next ? next.line - 1 : lines.length) - 1;
    while (end > part.line - 1 && (lines[end].trim() === '' || /^\s*(\/\/\/|#\[)/.test(lines[end]))) end -= 1;
    part.end = end + 1;
  });
  return { parts, lines: lines.length, tests };
}

/**
 * The folders and files of a boundary as a tree. `files` is a list of
 * `{ path, bytes, says }`, with `/` between folders.
 */
function tree(files) {
  const rootNode = { name: '', folders: new Map(), files: [] };
  for (const file of [...files].sort((left, right) => left.path.localeCompare(right.path))) {
    const names = file.path.split('/');
    let node = rootNode;
    for (const name of names.slice(0, -1)) {
      if (!node.folders.has(name)) node.folders.set(name, { name, folders: new Map(), files: [] });
      node = node.folders.get(name);
    }
    node.files.push({ ...file, name: names.at(-1) });
  }
  return rootNode;
}

function count(node) {
  let total = node.files.length;
  for (const folder of node.folders.values()) total += count(folder);
  return total;
}

function size(bytes) {
  return bytes < 1024 ? `${bytes} B` : `${Math.round(bytes / 1024)} KB`;
}

function treeHtml(node, depth) {
  const folders = [...node.folders.values()]
    .map(
      (folder) => `<details class="folder"${depth === 0 && folder.name === 'src' ? ' open' : ''}>
<summary>${icons.icon('folder')}<span class="name">${escape(folder.name)}</span><span class="meta">${count(folder)} file(s)</span></summary>
${treeHtml(folder, depth + 1)}
</details>`,
    )
    .join('\n');
  const files = node.files
    .map((file) => {
      const kind = fileKind(file.path);
      return `<div class="file" data-file="${escape(file.path)}">
<button class="row" data-load="${escape(file.path)}" aria-expanded="false">${icons.icon(kind.icon, kind.word)}<span class="name">${escape(file.name)}</span><span class="says">${escape(file.says || '')}</span><span class="meta">${escape(kind.word)} · ${size(file.bytes)}</span></button>
<div class="inside" hidden></div>
</div>`;
    })
    .join('\n');
  return `${folders}${files}`;
}

/** What is inside one file, as rows; sent when the file is opened. */
function fileHtml(relative, source) {
  const kind = fileKind(relative);
  if (!relative.endsWith('.rs')) {
    return `<p class="note">${escape(kind.word)} · <a href="#" data-editor="${escape(relative)}" data-line="1">${icons.icon('open')} open in the editor</a></p>${codeHtml(relative, source, 1, Math.min(source.split(/\r?\n/).length, 40))}`;
  }
  const { parts, lines, tests } = outline(source);
  const open = parts.filter((part) => part.open).length;
  const rows = parts
    .map(
      (part) => `<div class="part">
<button class="row" data-code="${escape(relative)}" data-from="${part.line}" data-to="${part.end}" aria-expanded="false">${icons.icon(part.kind, part.word)}<span class="name">${escape(part.name)}</span><span class="says">${escape(part.says || part.word)}</span><span class="meta">${part.open ? `${icons.icon('public', 'other code may use it')} ` : ''}line ${part.line}</span></button>
<div class="lines" hidden></div>
</div>`,
    )
    .join('\n');
  return `<p class="note">${lines} lines · ${parts.length} part(s), ${open} that other code may use${tests ? ` · ${tests} test(s)` : ''} · <a href="#" data-editor="${escape(relative)}" data-line="1">${icons.icon('open')} open in the editor</a></p>${rows || '<p class="note">Nothing named in this file.</p>'}`;
}

/** The real lines `from` to `to` of a file, numbered; at most 80 at a time. */
function codeHtml(relative, source, from, to) {
  const lines = source.split(/\r?\n/);
  const first = Math.max(1, from);
  const last = Math.min(lines.length, to, first + 79);
  const shown = lines
    .slice(first - 1, last)
    .map((line, index) => `<span class="n">${first + index}</span>${escape(line)}`)
    .join('\n');
  const more = Math.min(lines.length, to) > last ? `<p class="note">${Math.min(lines.length, to) - last} more line(s) · ` : '<p class="note">';
  return `<pre>${shown}</pre>${more}<a href="#" data-editor="${escape(relative)}" data-line="${first}">${icons.icon('open')} open in the editor at line ${first}</a></p>`;
}

/**
 * The page. `boundary` is `{ name, component, code }`; `files` the list for
 * `tree`; `records` the boundary's own pages as `{ label, path }`.
 */
function html({ boundary, files, records = [], nonce, cspSource }) {
  const total = files.reduce((sum, file) => sum + file.bytes, 0);
  const links = records
    .map((record) => `<a href="#" data-present="${escape(record.path)}">${icons.icon('page')} ${escape(record.label)}</a>`)
    .join(' · ');
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
<title>${escape(boundary.component)}</title>
<style>
body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 0 20px 40px; line-height: 1.5; max-width: 1100px; }
${icons.STYLE}
h1 { font-size: 18px; margin: 14px 0 2px; display: flex; gap: 8px; align-items: center; }
.note, .where { color: var(--vscode-descriptionForeground); font-size: 12px; margin: 4px 0 8px; }
a { color: var(--vscode-textLink-foreground); text-decoration: none; }
.folder { margin-left: 14px; }
.folder > summary { cursor: pointer; padding: 3px 4px; display: flex; gap: 8px; align-items: center; list-style: none; color: #9a6700; }
.folder > summary .name { color: var(--vscode-foreground); font-weight: 600; }
.file, .part { margin-left: 14px; }
.row { display: flex; gap: 8px; align-items: baseline; width: 100%; text-align: left; background: transparent; color: inherit; border: 0; padding: 3px 4px; font: inherit; cursor: pointer; border-radius: 3px; }
.row:hover { background: var(--vscode-list-hoverBackground); }
.row[aria-expanded="true"] { background: var(--vscode-list-inactiveSelectionBackground); }
.name { font-family: var(--vscode-editor-font-family); white-space: nowrap; }
.says { flex: 1; color: var(--vscode-descriptionForeground); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { color: var(--vscode-descriptionForeground); font-size: 11px; white-space: nowrap; }
.inside, .lines { margin: 2px 0 6px 22px; border-left: 2px solid var(--vscode-panel-border); padding-left: 8px; }
.i-code, .i-entry { color: #0969da; } .i-test { color: #1a7f37; } .i-settings { color: #57606a; }
.i-function { color: #8250df; } .i-shape { color: #0969da; } .i-choice { color: #bc4c00; } .i-contract { color: #1b7c83; } .i-constant { color: #57606a; } .i-public { color: #1a7f37; }
pre { font-family: var(--vscode-editor-font-family); font-size: 12px; background: var(--vscode-textCodeBlock-background); padding: 8px; overflow: auto; margin: 4px 0; }
.n { display: inline-block; width: 4ch; margin-right: 12px; text-align: right; color: var(--vscode-editorLineNumber-foreground); user-select: none; }
</style>
</head>
<body>
${icons.sprite()}
<h1>${icons.icon('boundary')} ${escape(boundary.component)}</h1>
<p class="where">The real code in <code>${escape(boundary.code)}/</code>: ${files.length} file(s), ${size(total)}. Open a folder, then a file to see its parts in plain words, then a part to see its lines.</p>
${links ? `<p class="where">${links}</p>` : ''}
${treeHtml(tree(files), 0)}
<script nonce="${nonce}">
const editor = acquireVsCodeApi();
const waiting = new Map();
document.addEventListener('click', (event) => {
  const target = event.target.closest('button, a');
  if (!target) return;
  const data = target.dataset;
  if (data.editor) { event.preventDefault(); editor.postMessage({ type: 'editor', file: data.editor, line: Number(data.line) }); return; }
  if (data.present) { event.preventDefault(); editor.postMessage({ type: 'present', path: data.present }); return; }
  const box = target.nextElementSibling;
  if (!box || !(data.load || data.code)) return;
  const open = target.getAttribute('aria-expanded') === 'true';
  target.setAttribute('aria-expanded', String(!open));
  box.hidden = open;
  if (open || box.dataset.filled) return;
  const id = String(waiting.size + 1) + ':' + Date.now();
  waiting.set(id, box);
  box.textContent = 'Reading…';
  editor.postMessage(data.load ? { type: 'file', id, file: data.load } : { type: 'lines', id, file: data.code, from: Number(data.from), to: Number(data.to) });
});
window.addEventListener('message', (event) => {
  const box = waiting.get(event.data.id);
  if (!box) return;
  waiting.delete(event.data.id);
  box.innerHTML = event.data.html;
  box.dataset.filled = '1';
});
</script>
</body>
</html>`;
}

module.exports = { describe, fileKind, outline, tree, fileHtml, codeHtml, html, plain };
