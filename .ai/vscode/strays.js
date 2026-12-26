// The files an AI reads as instructions, and the templates, wherever they sit
// in a project: which are where they are expected, and which are strays.
// The obvious places are read at once; the rest of the project is walked a few
// folders at a time, so the search never competes with the work.
// Pure: names and folder listings in, findings or HTML out. Tested by strays.test.js.
'use strict';

/** Who reads a file of this name as instructions. */
const READ_BY_NAME = {
  'AGENTS.md': 'any AI agent',
  'CLAUDE.md': 'Claude',
  'CLAUDE.local.md': 'Claude',
  'GEMINI.md': 'Gemini',
  '.cursorrules': 'Cursor',
  '.windsurfrules': 'Windsurf',
  '.clinerules': 'Cline',
  '.goosehints': 'Goose',
  'copilot-instructions.md': 'GitHub Copilot',
  'SKILL.md': 'an agent, as a skill',
  'CONVENTIONS.md': 'Aider and other agents',
  'llms.txt': 'any AI reading the project as a site',
};

/** Who reads a file at a path of this shape as instructions. */
const READ_BY_PLACE = [
  [/(^|\/)\.cursor\/rules\/[^/]+\.mdc?$/, 'Cursor'],
  [/(^|\/)\.github\/instructions\/[^/]+\.instructions\.md$/, 'GitHub Copilot'],
  [/(^|\/)\.claude\/(commands|agents|skills)\/.+\.md$/, 'Claude'],
  [/(^|\/)\.ai\/agents\/[^/]+\.md$/, 'a specialist agent of this project'],
];

/** Where instructions are expected in a project that follows the framework. */
const EXPECTED = [
  /^AGENTS\.md$/,
  /^CLAUDE\.md$/,
  /^GEMINI\.md$/,
  /^\.ai\/AGENTS\.md$/,
  /^\.ai\/agents\/[^/]+\.md$/,
  /^\.claude\/commands\/[^/]+\.md$/,
  /^\.github\/copilot-instructions\.md$/,
];

/** Folders read at once, without walking: where instructions and templates usually are. */
const OBVIOUS = [
  '',
  '.ai',
  '.ai/agents',
  '.ai/templates',
  '.claude',
  '.claude/commands',
  '.claude/agents',
  '.claude/skills',
  '.github',
  '.github/instructions',
  '.cursor',
  '.cursor/rules',
  'templates',
  'docs/templates',
];

/** Folders never walked: build output, dependencies, and the owner's own prompts. */
const SKIPPED = new Set([
  'node_modules',
  'target',
  'dist',
  'build',
  'out',
  'vendor',
  'corpus',
  'artifacts',
  'venv',
  '__pycache__',
]);
const SKIPPED_PATHS = new Set(['.ai/chats']);
/** Hidden folders that are walked; every other hidden folder is left alone. */
const HIDDEN_WALKED = new Set(['.ai', '.claude', '.github', '.cursor']);
const DEEPEST = 16;
const TEMPLATE_KINDS = /\.(md|mdx|toml|json|ya?ml|txt)$/i;

function escape(text) {
  return String(text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function nameOf(relative) {
  return relative.slice(relative.lastIndexOf('/') + 1);
}

function folderOf(relative) {
  const at = relative.lastIndexOf('/');
  return at < 0 ? '' : relative.slice(0, at);
}

/**
 * What a file is to an AI, from its path alone: instructions and who reads
 * them, a template, or nothing (undefined).
 */
function classify(relative) {
  const name = nameOf(relative);
  if (READ_BY_NAME[name]) return { kind: 'instructions', reader: READ_BY_NAME[name] };
  // A folder's README is its index, not instructions of its own.
  for (const [shape, reader] of name === 'README.md' ? [] : READ_BY_PLACE) {
    if (shape.test(relative)) return { kind: 'instructions', reader };
  }
  const inTemplates = /(^|\/)templates?\//i.test(relative);
  // By name only when the name ends in the word: `x-template.md`, `PULL_REQUEST_TEMPLATE.md`.
  // A record that merely mentions templates in its name is not one.
  if (TEMPLATE_KINDS.test(name) && (inTemplates || /(^|[-_.])templates?\.[a-z]+$/i.test(name))) {
    return { kind: 'template', reader: 'whoever starts new work from it' };
  }
  return undefined;
}

/** True when instructions sit where the framework expects them. */
function expected(relative) {
  return EXPECTED.some((shape) => shape.test(relative));
}

/** The folder whose work a file of instructions would govern, in plain words. */
function scope(relative) {
  let folder = folderOf(relative);
  // A provider's own folder speaks for the folder that holds it.
  folder = folder.replace(/(^|\/)\.(ai|claude|cursor|github)(\/.*)?$/, '');
  return folder === '' ? 'the whole project' : `${folder}/`;
}

function walkable(relative, name, depth) {
  if (depth >= DEEPEST || SKIPPED.has(name) || SKIPPED_PATHS.has(relative)) return false;
  return !name.startsWith('.') || HIDDEN_WALKED.has(name);
}

function join(folder, name) {
  return folder === '' ? name : `${folder}/${name}`;
}

function note(found, relative) {
  const what = classify(relative);
  if (what) found[relative] = what;
}

/**
 * The first look: the obvious folders only, each read once and not entered.
 * `read(folder)` returns the folder's entries as `{ name, directory }`, or
 * undefined when it cannot be read.
 */
function firstLook(read) {
  const found = {};
  for (const folder of OBVIOUS) {
    for (const entry of read(folder) || []) {
      if (!entry.directory) note(found, join(folder, entry.name));
    }
  }
  return found;
}

/** A search that has looked nowhere yet beyond what was already found. */
function begin(found) {
  return { found: { ...found }, pass: { queue: [''], found: {}, folders: 0 }, folders: 0, finishedAt: undefined };
}

/**
 * One small step of the walk: at most `budget` folders are read. When the
 * last folder is read, what the walk found replaces what was shown, so a file
 * that is gone leaves the list, and the walk rests until `again` starts it.
 */
function step(state, read, budget, now) {
  if (!state.pass) return state;
  const pass = { queue: [...state.pass.queue], found: { ...state.pass.found }, folders: state.pass.folders };
  const found = { ...state.found };
  for (let taken = 0; taken < budget && pass.queue.length > 0; taken += 1) {
    const folder = pass.queue.shift();
    const depth = folder === '' ? 0 : folder.split('/').length;
    pass.folders += 1;
    for (const entry of read(folder) || []) {
      const relative = join(folder, entry.name);
      if (entry.directory) {
        if (walkable(relative, entry.name, depth)) pass.queue.push(relative);
      } else {
        note(pass.found, relative);
        // A finding is shown as soon as it is made, not only when the walk ends.
        note(found, relative);
      }
    }
  }
  if (pass.queue.length > 0) return { ...state, found, pass };
  return { found: pass.found, pass: undefined, folders: pass.folders, finishedAt: now };
}

/** Starts the walk again once it has rested `restMinutes` since it finished. */
function again(state, now, restMinutes) {
  if (state.pass || state.finishedAt === undefined) return state;
  if (now - state.finishedAt < restMinutes * 60000) return state;
  return { ...state, pass: { queue: [''], found: {}, folders: 0 } };
}

/**
 * The findings as a person reads them: what is where it is expected, what may
 * be a stray, and the templates, each sorted by path.
 */
function groups(found) {
  const rows = Object.entries(found)
    .map(([relative, what]) => ({ relative, ...what, scope: scope(relative) }))
    .sort((left, right) => left.relative.localeCompare(right.relative));
  const instructions = rows.filter((row) => row.kind === 'instructions');
  return {
    expected: instructions.filter((row) => expected(row.relative)),
    strays: instructions.filter((row) => !expected(row.relative)),
    templates: rows.filter((row) => row.kind === 'template'),
  };
}

/** How far the walk has come, in one line. */
function progress(state, clock) {
  if (state.pass) {
    return `Still looking: ${state.pass.folders.toLocaleString('en-US')} folders read, ${state.pass.queue.length.toLocaleString('en-US')} waiting`;
  }
  return `Looked through all ${state.folders.toLocaleString('en-US')} folders at ${clock(state.finishedAt)}`;
}

/** One found file in a window of its own: what it is, then its text as written. */
function html({ relative, what, text, canEdit, nonce, cspSource }) {
  const lines = text === '' ? 0 : text.replace(/\r?\n$/, '').split(/\r?\n/).length;
  const place =
    what.kind === 'template'
      ? 'a template'
      : expected(relative)
        ? 'where instructions are expected'
        : 'a possible stray: instructions outside the expected places';
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
<title>${escape(relative)}</title>
<style>
body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 0 20px 40px; line-height: 1.5; max-width: 1000px; }
h1 { font-size: 18px; margin: 14px 0 2px; }
.facts { position: sticky; top: 0; background: var(--vscode-editor-background); border-bottom: 1px solid var(--vscode-panel-border); padding: 8px 0; display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
.fact { font-size: 12px; padding: 2px 8px; border-radius: 10px; border: 1px solid var(--vscode-panel-border); }
.stray { color: #bc4c00; } .good { color: #1a7f37; }
pre { white-space: pre-wrap; word-break: break-word; font-family: var(--vscode-editor-font-family); font-size: 13px; }
button { color: var(--vscode-button-foreground); background: var(--vscode-button-background); border: 0; padding: 4px 10px; cursor: pointer; font: inherit; }
button.second { color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); }
</style>
</head>
<body>
<h1>${escape(relative)}</h1>
<div class="facts">
<span class="fact">read by ${escape(what.reader)}</span>
<span class="fact">would govern ${escape(scope(relative))}</span>
<span class="fact ${place.startsWith('a possible stray') ? 'stray' : 'good'}">${escape(place)}</span>
<span class="fact">${lines.toLocaleString('en-US')} lines</span>
${canEdit ? '<button data-do="edit">Read and edit in parts</button>' : ''}
<button class="second" data-do="open">Open the file</button>
</div>
<pre>${escape(text)}</pre>
<script nonce="${nonce}">
const editor = acquireVsCodeApi();
document.addEventListener('click', (event) => {
  const button = event.target.closest('button');
  if (button) editor.postMessage({ type: button.dataset.do });
});
</script>
</body>
</html>`;
}

module.exports = { classify, expected, scope, firstLook, begin, step, again, groups, progress, html, OBVIOUS };
