// Wires model.js to the editor. No logic of its own: what a page means is in
// model.js, where it is tested without the editor.
'use strict';

const vscode = require('vscode');
const fs = require('node:fs');
const path = require('node:path');
const model = require('./model.js');
const present = require('./present.js');
const instructions = require('./instructions.js');
const code = require('./code.js');
const strays = require('./strays.js');

const COLOURS = {
  CONFLICT: 'charts.red',
  OVERLAP: 'charts.orange',
  UNCLEAR: 'charts.blue',
  PLAN: 'charts.purple',
  MEMORY: 'charts.yellow',
  SETTING: 'charts.foreground',
};

/** The settings this plugin declares: the only ones a card may switch. */
const SETTINGS = require('./package.json').contributes.configuration.properties;

function root() {
  const folder = (vscode.workspace.workspaceFolders || []).find((candidate) =>
    fs.existsSync(path.join(candidate.uri.fsPath, '.ai', 'README.md')),
  );
  return folder ? folder.uri.fsPath : undefined;
}

function markdownFiles(directory) {
  if (!directory || !fs.existsSync(directory)) return [];
  return fs
    .readdirSync(directory)
    .filter((name) => name.endsWith('.md') && name !== 'README.md' && name !== 'AGENTS.md')
    .sort()
    .map((name) => path.join(directory, name));
}

function icon(name, colour) {
  return new vscode.ThemeIcon(name, colour ? new vscode.ThemeColor(colour) : undefined);
}

function fileNode(file, label, description) {
  const node = new vscode.TreeItem(label, vscode.TreeItemCollapsibleState.None);
  node.description = description;
  node.resourceUri = vscode.Uri.file(file);
  node.tooltip = file;
  node.iconPath = icon('go-to-file');
  node.command = { command: 'rrflowAi.openFile', title: 'Open', arguments: [file] };
  return node;
}

class Tree {
  constructor(load) {
    this.load = load;
    this.changed = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.changed.event;
  }
  refresh() {
    this.changed.fire(undefined);
  }
  getTreeItem(node) {
    return node;
  }
  getChildren(node) {
    if (node) return node.children || [];
    try {
      return this.load();
    } catch (error) {
      const failed = new vscode.TreeItem(`Could not read: ${error.message}`);
      failed.iconPath = icon('error', 'charts.red');
      return [failed];
    }
  }
}

function group(label, children, description, expanded) {
  const node = new vscode.TreeItem(
    label,
    expanded
      ? vscode.TreeItemCollapsibleState.Expanded
      : vscode.TreeItemCollapsibleState.Collapsed,
  );
  node.description = description;
  node.children = children;
  return node;
}

function questions(base) {
  return markdownFiles(path.join(base, '.ai', 'questions'))
    .reverse()
    .map((file) => {
      const page = model.parseQuestionPage(fs.readFileSync(file, 'utf8'));
      const waiting = page.items.filter((item) => item.waiting).length;
      const items = page.items.map((item) => {
        const node = new vscode.TreeItem(
          `${item.number}. ${item.title}`,
          item.files.length
            ? vscode.TreeItemCollapsibleState.Collapsed
            : vscode.TreeItemCollapsibleState.None,
        );
        node.description = item.waiting ? `${item.mark.toLowerCase()} · waiting for you` : item.answer;
        node.tooltip = item.waiting
          ? `${item.mark}: waiting for your answer`
          : `${item.mark}: ${item.answer}`;
        node.iconPath = item.waiting
          ? icon('circle-filled', COLOURS[item.mark])
          : icon('pass-filled', 'charts.green');
        node.contextValue = item.waiting ? 'rrflowAi.waiting' : 'rrflowAi.answered';
        node.page = file;
        node.item = item;
        node.children = item.files.map((link) =>
          fileNode(path.resolve(path.dirname(file), link.target), link.label, link.target),
        );
        node.command = { command: 'rrflowAi.present', title: 'Present', arguments: [file] };
        return node;
      });
      const node = group(
        page.title.replace(/^Questions? for the owner:\s*/i, ''),
        items,
        waiting ? `${waiting} waiting` : 'all answered',
        waiting > 0,
      );
      node.iconPath = waiting ? icon('question', 'charts.purple') : icon('check', 'charts.green');
      node.contextValue = 'rrflowAi.question';
      node.page = file;
      return node;
    });
}

function sessions(base) {
  return markdownFiles(path.join(base, '.ai', 'sessions'))
    .reverse()
    .map((file) => {
      const session = model.parseSession(fs.readFileSync(file, 'utf8'));
      const sections = session.sections.map((section) => {
        const node = new vscode.TreeItem(section.heading);
        node.iconPath = icon('list-flat');
        node.tooltip = new vscode.MarkdownString(section.text);
        node.command = { command: 'rrflowAi.openPreview', title: 'Open', arguments: [file] };
        return node;
      });
      const files = group(
        'Files that matter',
        session.files.map((relative) => {
          const full = path.join(base, relative);
          const node = fileNode(full, path.basename(relative), path.dirname(relative));
          if (!fs.existsSync(full)) {
            node.iconPath = icon('circle-slash');
            node.command = undefined;
            node.description = `${path.dirname(relative)} · named in part`;
          }
          return node;
        }),
        String(session.files.length),
        false,
      );
      const node = group(session.title, [...sections, files], undefined, false);
      node.iconPath = icon('history');
      node.contextValue = 'rrflowAi.session';
      node.page = file;
      return node;
    });
}

function boundaries(base) {
  const folder = path.join(base, '.ai', 'docs');
  const patternFile = path.join(folder, 'pattern.toml');
  if (!fs.existsSync(patternFile)) {
    const none = new vscode.TreeItem('No boundary folder is defined yet');
    none.iconPath = icon('info');
    return [none];
  }
  const pattern = model.parsePattern(fs.readFileSync(patternFile, 'utf8'));
  const meaning = pattern.meaning || {};
  const states = model.boundaryStates(pattern, (name) => {
    const directory = path.join(folder, name);
    return fs.existsSync(directory) ? fs.readdirSync(directory) : [];
  });
  const open = (file) =>
    file.endsWith('.md')
      ? { command: 'rrflowAi.present', title: 'Present', arguments: [file] }
      : { command: 'rrflowAi.openFile', title: 'Open', arguments: [file] };
  const nodes = states.map((state) => {
    const directory = path.join(folder, state.name);
    const children = [];
    for (const item of state.required) {
      const file = path.join(directory, item.file);
      const node = new vscode.TreeItem(item.file);
      node.description = item.present ? meaning[item.file] : 'required by the pattern, and missing';
      node.iconPath = item.present ? icon('pass-filled', 'charts.green') : icon('error', 'charts.red');
      if (item.present) node.command = open(file);
      children.push(node);
    }
    for (const name of [...state.optional, ...state.extra, ...state.undeclared]) {
      const full = path.join(directory, name);
      const isFolder = fs.statSync(full).isDirectory();
      const inside = isFolder ? markdownFiles(full) : [];
      const node = new vscode.TreeItem(
        isFolder ? `${name}/` : name,
        isFolder && inside.length
          ? vscode.TreeItemCollapsibleState.Collapsed
          : vscode.TreeItemCollapsibleState.None,
      );
      const undeclared = state.undeclared.includes(name);
      node.description = undeclared ? 'not in the pattern' : meaning[name] || 'declared for this boundary';
      node.iconPath = undeclared
        ? icon('warning', 'charts.orange')
        : icon(isFolder ? 'folder' : 'file');
      if (isFolder) {
        node.children = inside.map((file) => {
          const child = fileNode(file, path.basename(file), undefined);
          child.command = open(file);
          return child;
        });
      } else {
        node.command = open(full);
      }
      children.push(node);
    }
    const codeFolder = path.join(base, state.code);
    const codeNode = new vscode.TreeItem(`code: ${state.code}/`);
    codeNode.iconPath = icon('code');
    codeNode.description = fs.existsSync(codeFolder) ? 'see its real code, in plain words' : 'this folder does not exist';
    if (fs.existsSync(codeFolder)) {
      codeNode.command = { command: 'rrflowAi.code', title: 'See the code', arguments: [state.name] };
    }
    children.push(codeNode);
    const missing = state.required.filter((item) => !item.present).length;
    const node = group(
      state.component,
      children,
      missing ? `${missing} required file(s) missing` : state.name,
      false,
    );
    node.iconPath = missing ? icon('error', 'charts.red') : icon('symbol-namespace');
    return node;
  });
  const patternNode = new vscode.TreeItem('The pattern (pattern.toml)');
  patternNode.iconPath = icon('symbol-ruler');
  patternNode.description = `${(pattern.fixed.required || []).length} required, ${(pattern.fixed.optional || []).length} optional names`;
  patternNode.command = open(patternFile);
  return [patternNode, ...nodes];
}

function agents(base) {
  const files = markdownFiles(path.join(base, '.ai', 'agents'));
  if (files.length === 0) {
    const none = new vscode.TreeItem('No specialist agent is defined yet');
    none.iconPath = icon('info');
    return [none];
  }
  return files.map((file) => {
    const agent = model.parseAgent(fs.readFileSync(file, 'utf8'));
    const node = fileNode(file, agent.title, `${agent.lines} lines`);
    node.iconPath = icon('person');
    node.command = { command: 'rrflowAi.openPreview', title: 'Open', arguments: [file] };
    return node;
  });
}

/** A folder's entries for the search, or nothing when it cannot be read. */
function listing(base) {
  return (folder) => {
    try {
      return fs
        .readdirSync(path.join(base, folder), { withFileTypes: true })
        .map((entry) => ({ name: entry.name, directory: entry.isDirectory() }));
    } catch (error) {
      return undefined;
    }
  };
}

/**
 * The search for instruction files and templates: the obvious places at once,
 * then the whole project a few folders at a time, on the owner's settings.
 * What a finished walk found is remembered for the next time the editor opens.
 */
function search(base, memory, changed) {
  const read = listing(base);
  const setting = (key, fallback) => vscode.workspace.getConfiguration('rrflow').get(key, fallback);
  let state = strays.begin({ ...((memory && memory.get('rrflowAi.found')) || {}), ...strays.firstLook(read) });
  const advance = (folders) => {
    const before = state;
    state = strays.again(state, Date.now(), setting('search.minutesBetweenWalks', 30));
    state = strays.step(state, read, folders, Date.now());
    if (state === before) return;
    if (!state.pass && memory) memory.update('rrflowAi.found', state.found);
    changed();
  };
  const timer = setInterval(
    () => {
      if (setting('search.enabled', true)) advance(setting('search.foldersPerStep', 20));
    },
    Math.max(1, setting('search.secondsBetweenSteps', 5)) * 1000,
  );
  // The search never keeps the editor's host alive on its own.
  if (timer.unref) timer.unref();
  return {
    state: () => state,
    /** Walks to the end now, when the owner asks for it. */
    finish: () => {
      state = strays.again(state, Date.now(), 0);
      while (state.pass) advance(500);
    },
    dispose: () => clearInterval(timer),
  };
}

function found(base, searching) {
  const state = searching.state();
  const sorted = strays.groups(state.found);
  const nodes = (rows) =>
    rows
      .filter((row) => fs.existsSync(path.join(base, row.relative)))
      .map((row) => {
        const file = path.join(base, row.relative);
        const node = fileNode(file, row.relative, row.kind === 'template' ? 'template' : `read by ${row.reader}`);
        node.tooltip = `${row.relative}\nwould govern ${row.scope}`;
        node.command = { command: 'rrflowAi.viewFound', title: 'View', arguments: [file] };
        return node;
      });
  const [stray, expected, templates] = [nodes(sorted.strays), nodes(sorted.expected), nodes(sorted.templates)];
  const status = new vscode.TreeItem(
    strays.progress(state, (at) => new Date(at).toLocaleTimeString()),
    vscode.TreeItemCollapsibleState.None,
  );
  status.iconPath = icon(state.pass ? 'sync' : 'check');
  status.command = { command: 'rrflowAi.lookNow', title: 'Look through everything now' };
  status.tooltip = 'Click to look through the whole project now.';
  return [
    group('Possible strays', stray, `${stray.length}`, true),
    group('Where instructions are expected', expected, `${expected.length}`, false),
    group('Templates', templates, `${templates.length}`, false),
    status,
  ];
}

const viewers = new Map();

/** One found file in a window of its own, as it is written. */
async function viewFound(file, base) {
  const relative = file ? path.relative(base, file).replaceAll('\\', '/') : '..';
  const what = strays.classify(relative);
  if (relative.startsWith('..') || path.isAbsolute(relative) || !what || !fs.existsSync(file)) {
    vscode.window.showWarningMessage('RRFlow: only an instruction file or a template of this project can be shown here.');
    return undefined;
  }
  let panel = viewers.get(file);
  if (panel) {
    panel.reveal(undefined, true);
  } else {
    panel = vscode.window.createWebviewPanel(
      'rrflowAi.found',
      `Found: ${relative}`,
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: false },
      { enableScripts: true },
    );
    viewers.set(file, panel);
    panel.onDidDispose(() => viewers.delete(file));
    panel.webview.onDidReceiveMessage((message) => {
      if (message.type === 'edit') vscode.commands.executeCommand('rrflowAi.edit', file);
      if (message.type === 'open') vscode.commands.executeCommand('rrflowAi.openFile', file);
    });
    if (vscode.workspace.getConfiguration('rrflow').get('present.where', 'window') === 'window') {
      try {
        await vscode.commands.executeCommand('workbench.action.moveEditorToNewWindow');
      } catch (error) {
        // An editor that cannot open a second window keeps the page beside.
      }
    }
  }
  panel.webview.html = strays.html({
    relative,
    what,
    text: fs.readFileSync(file, 'utf8'),
    canEdit: editable(base, file),
    nonce: nonce(),
    cspSource: panel.webview.cspSource,
  });
  return panel;
}

function decisions(base) {
  const index = path.join(base, '.ai', 'decisions', 'README.md');
  if (!fs.existsSync(index)) return [];
  return model.listDecisions(fs.readFileSync(index, 'utf8')).map((decision) => {
    const file = path.join(base, '.ai', 'decisions', decision.file);
    const node = fileNode(file, decision.title, decision.state);
    node.iconPath = icon('law');
    node.command = { command: 'rrflowAi.openPreview', title: 'Open', arguments: [file] };
    return node;
  });
}

async function answer(node, refresh) {
  if (!node || !node.item || !node.page) return;
  const item = node.item;
  const own = { label: 'Other…', description: 'Type your own answer' };
  const picked = await vscode.window.showQuickPick(
    [
      ...item.options.map((option) => ({
        label: `${option.letter}.`,
        description: option.text,
        answer: `${option.letter}. ${option.text}`,
      })),
      own,
    ],
    { title: `${item.number}. ${item.title}`, placeHolder: 'Your answer', matchOnDescription: true },
  );
  if (!picked) return;
  let words = picked.answer;
  let how = 'asked as a choice';
  if (picked === own) {
    words = await vscode.window.showInputBox({
      title: `${item.number}. ${item.title}`,
      prompt: 'Your answer, in your own words',
    });
    how = 'asked directly';
  }
  if (!words) return;
  const text = fs.readFileSync(node.page, 'utf8');
  const day = new Date().toISOString().slice(0, 10);
  fs.writeFileSync(node.page, model.answerItem(text, item.number, words, day, how));
  refresh();
  vscode.window.showInformationMessage(`Answer recorded in ${path.basename(node.page)}.`);
}

async function copy(node) {
  if (!node || !node.page) return;
  const text = fs.readFileSync(node.page, 'utf8');
  const base = root();
  const relative = base ? path.relative(base, node.page).replaceAll('\\', '/') : node.page;
  const parts = [];
  if (node.contextValue === 'rrflowAi.session') {
    const session = model.parseSession(text);
    for (const section of session.sections) {
      parts.push({ label: section.heading, value: `## ${section.heading}\n\n${section.text}` });
    }
    parts.push({ label: 'The list of files', value: session.files.join('\n') });
  } else if (node.item) {
    const item = node.item;
    parts.push({ label: 'The question', value: `${item.number}. ${item.mark}: ${item.title}` });
    parts.push({ label: 'Its files', value: item.files.map((file) => file.target).join('\n') });
    parts.push({
      label: 'Its options',
      value: item.options.map((option) => `${option.letter}. ${option.text}`).join('\n'),
    });
    parts.push({ label: 'The answer', value: item.answer });
  }
  parts.push({ label: 'The path of this page', value: relative });
  parts.push({ label: 'The whole page', value: text });
  const picked = await vscode.window.showQuickPick(parts, {
    canPickMany: true,
    title: 'Copy which parts?',
  });
  if (!picked || picked.length === 0) return;
  await vscode.env.clipboard.writeText(picked.map((part) => part.value).join('\n\n'));
  vscode.window.showInformationMessage(`Copied ${picked.length} part(s).`);
}

// One panel for each page that is presented; presenting it again brings the
// same panel forward.
const panels = new Map();

function nonce() {
  return require('node:crypto').randomBytes(16).toString('hex');
}

async function render(panel, file, base) {
  const text = fs.readFileSync(file, 'utf8');
  const relative = path.relative(base, file).replaceAll('\\', '/');
  let body;
  try {
    body = await vscode.commands.executeCommand('markdown.api.render', text);
  } catch (error) {
    body = undefined;
  }
  if (typeof body !== 'string') {
    body = `<pre>${text.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</pre>`;
  }
  panel.title = path.basename(file, '.md');
  panel.webview.html = present.pageHtml({
    relative,
    text,
    body,
    nonce: nonce(),
    cspSource: panel.webview.cspSource,
    settings: SETTINGS,
  });
}

/** Presents a page of `.ai/` in a panel of its own, beside what is open. */
const SHOWN = new Set(['.rs', '.toml', '.md', '.json']);
const SKIPPED = new Set(['target', 'corpus', 'artifacts', 'node_modules']);

/** The files of a boundary's code folder that are shown, with what each says it is for. */
function codeFiles(folder) {
  const files = [];
  const head = Buffer.alloc(4096);
  const walk = (directory) => {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      if (entry.name.startsWith('.') || files.length >= 3000) continue;
      const full = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        if (!SKIPPED.has(entry.name)) walk(full);
      } else if (entry.isFile() && SHOWN.has(path.extname(entry.name))) {
        // Only the top of a file is read here; the rest waits until it is opened.
        const handle = fs.openSync(full, 'r');
        const read = fs.readSync(handle, head, 0, head.length, 0);
        fs.closeSync(handle);
        files.push({
          path: path.relative(folder, full).replaceAll('\\', '/'),
          bytes: fs.statSync(full).size,
          says: code.describe(entry.name, head.toString('utf8', 0, read)),
        });
      }
    }
  };
  walk(folder);
  return files;
}

const codePanels = new Map();

/** The code of one declared boundary, in a window of its own. */
async function showCode(base, name, refresh) {
  const patternFile = path.join(base, '.ai', 'docs', 'pattern.toml');
  const pattern = fs.existsSync(patternFile) ? model.parsePattern(fs.readFileSync(patternFile, 'utf8')) : {};
  const declared = pattern.boundaries || {};
  if (!Object.hasOwn(declared, name || '')) {
    vscode.window.showWarningMessage(`RRFlow: "${model.pointText(name)}" is not a part of RRFlow that has a folder of records yet.`);
    return undefined;
  }
  const boundary = { name, component: declared[name].component || name, code: declared[name].code };
  const folder = path.resolve(base, boundary.code);
  if (!folder.startsWith(base + path.sep) || !fs.existsSync(folder)) {
    vscode.window.showWarningMessage(`RRFlow: the code folder ${boundary.code} does not exist.`);
    return undefined;
  }
  let panel = codePanels.get(name);
  if (panel) {
    panel.reveal(undefined, true);
    return panel;
  }
  panel = vscode.window.createWebviewPanel(
    'rrflowAi.code',
    `Code: ${boundary.component}`,
    { viewColumn: vscode.ViewColumn.Beside, preserveFocus: false },
    { enableScripts: true, retainContextWhenHidden: true },
  );
  codePanels.set(name, panel);
  if (vscode.workspace.getConfiguration('rrflow').get('present.where', 'window') === 'window') {
    try {
      await vscode.commands.executeCommand('workbench.action.moveEditorToNewWindow');
    } catch (error) {
      // An editor that cannot open a second window keeps the page beside.
    }
  }
  panel.onDidDispose(() => codePanels.delete(name));
  const files = codeFiles(folder);
  const known = new Set(files.map((file) => file.path));
  const meaning = { 'README.md': 'What it is', 'boundary.md': 'Its plumbing', 'status.md': 'What is built' };
  const records = Object.entries(meaning)
    .map(([file, label]) => ({ label, path: `.ai/docs/${name}/${file}` }))
    .filter((record) => fs.existsSync(path.join(base, record.path)));
  panel.webview.onDidReceiveMessage(async (message) => {
    if (message.type === 'present') {
      const record = records.find((candidate) => candidate.path === message.path);
      if (record) await presentPage(path.join(base, record.path), base, refresh);
      return;
    }
    // Only a file that was listed in this window is read or opened.
    if (!known.has(message.file)) return;
    const full = path.join(folder, message.file);
    if (message.type === 'editor') {
      const line = Math.max(1, Number(message.line) || 1) - 1;
      const options = { viewColumn: vscode.ViewColumn.One };
      if (vscode.Range) options.selection = new vscode.Range(line, 0, line, 0);
      vscode.window.showTextDocument(vscode.Uri.file(full), options);
    } else if (message.type === 'file') {
      panel.webview.postMessage({ id: message.id, html: code.fileHtml(message.file, fs.readFileSync(full, 'utf8')) });
    } else if (message.type === 'lines') {
      panel.webview.postMessage({
        id: message.id,
        html: code.codeHtml(message.file, fs.readFileSync(full, 'utf8'), Number(message.from), Number(message.to)),
      });
    }
  });
  panel.webview.html = code.html({
    boundary,
    files,
    records,
    nonce: nonce(),
    cspSource: panel.webview.cspSource,
  });
  return panel;
}

/** Whether a file may be read and edited here: a page of this project's instructions. */
function editable(base, file) {
  const relative = path.relative(base, file).replaceAll('\\', '/');
  if (relative.startsWith('..') || path.isAbsolute(relative) || !relative.endsWith('.md')) return false;
  if (relative.startsWith('.ai/chats/')) return false;
  return relative.startsWith('.ai/') || path.basename(relative) === 'AGENTS.md';
}

/** The length a page of instructions should have, where the framework sets one. */
function lineLimit(relative) {
  if (relative === 'AGENTS.md') return { least: 150, most: 175 };
  if (path.basename(relative) === 'AGENTS.md' || relative.startsWith('.ai/agents/')) return { most: 175 };
  return undefined;
}

const editors = new Map();

async function renderEditor(panel, file, base, state) {
  const text = fs.readFileSync(file, 'utf8');
  const relative = path.relative(base, file).replaceAll('\\', '/');
  const missing = [];
  for (const group of instructions.parse(text).groups) {
    for (const entry of group.entries) {
      for (const link of instructions.links(entry.raw)) {
        const target = path.resolve(path.dirname(file), link.target.split('#')[0]);
        if (link.target.split('#')[0] && !fs.existsSync(target)) missing.push(link.target);
      }
    }
  }
  panel.webview.html = instructions.html({
    relative,
    text,
    nonce: nonce(),
    cspSource: panel.webview.cspSource,
    missing,
    limit: lineLimit(relative),
    edits: state.edits,
  });
}

/**
 * A page of instructions in a window of its own, read as groups of entries.
 * A saved entry is written to the file and recorded for the session to read.
 */
async function editPage(file, base, refresh) {
  if (!file || !fs.existsSync(file) || !editable(base, file)) {
    vscode.window.showWarningMessage('RRFlow: only AGENTS.md or a page under .ai/ can be read and edited here.');
    return undefined;
  }
  const relative = path.relative(base, file).replaceAll('\\', '/');
  let open = editors.get(file);
  if (open) {
    open.panel.reveal(undefined, true);
    await renderEditor(open.panel, file, base, open.state);
    return open.panel;
  }
  const panel = vscode.window.createWebviewPanel(
    'rrflowAi.edit',
    `Edit: ${path.basename(file, '.md')}`,
    { viewColumn: vscode.ViewColumn.Beside, preserveFocus: false },
    { enableScripts: true, retainContextWhenHidden: true },
  );
  const state = { edits: 0 };
  editors.set(file, { panel, state });
  if (vscode.workspace.getConfiguration('rrflow').get('present.where', 'window') === 'window') {
    try {
      await vscode.commands.executeCommand('workbench.action.moveEditorToNewWindow');
    } catch (error) {
      // An editor that cannot open a second window keeps the page beside.
    }
  }
  panel.onDidDispose(() => editors.delete(file));
  const log = () => path.join(base, '.ai', 'chats', `edits-${new Date().toISOString().slice(0, 10)}.md`);
  panel.webview.onDidReceiveMessage(async (message) => {
    if (message.type === 'saveEntry') {
      try {
        const before = fs.readFileSync(file, 'utf8');
        const page = instructions.parse(before);
        const group = page.groups.find((candidate) =>
          candidate.entries.some((entry) => entry.start === message.start),
        );
        const after = instructions.applyEdit(before, message.start, message.end, message.was, message.text);
        fs.writeFileSync(file, after);
        fs.mkdirSync(path.dirname(log()), { recursive: true });
        fs.appendFileSync(
          log(),
          instructions.editRecord({
            stamp: new Date().toISOString(),
            relative,
            heading: group ? group.heading : '',
            was: String(message.was),
            now: String(message.text).replace(/\s+$/, ''),
          }),
        );
        state.edits += 1;
        vscode.window.showInformationMessage(`Saved in ${relative}.`);
      } catch (error) {
        vscode.window.showWarningMessage(`RRFlow: ${error.message}`);
      }
      refresh();
      await renderEditor(panel, file, base, state);
    } else if (message.type === 'send') {
      if (!state.edits) return;
      const where = path.relative(base, log()).replaceAll('\\', '/');
      fs.appendFileSync(log(), `### ${new Date().toISOString()} sent ${relative}: ${state.edits} change(s)\n\n`);
      await vscode.env.clipboard.writeText(
        `I changed ${relative} in the RRFlow plugin (${state.edits} change(s)). What I changed is in ${where}. Read it and carry it through.`,
      );
      vscode.window.showInformationMessage(
        `RRFlow: ${state.edits} change(s) recorded in ${where}. A sentence for the AI is copied: paste it into the chat.`,
      );
      state.edits = 0;
      await renderEditor(panel, file, base, state);
    } else if (message.type === 'open') {
      const target = path.resolve(path.dirname(file), String(message.target).split('#')[0]);
      if (!target.startsWith(base + path.sep) || !fs.existsSync(target)) return;
      if (editable(base, target)) await editPage(target, base, refresh);
      else if (fs.statSync(target).isFile()) {
        vscode.window.showTextDocument(vscode.Uri.file(target), { viewColumn: vscode.ViewColumn.One });
      }
    } else if (message.type === 'openSelf') {
      vscode.window.showTextDocument(vscode.Uri.file(file), { viewColumn: vscode.ViewColumn.One });
    }
  });
  await renderEditor(panel, file, base, state);
  return panel;
}

/**
 * Every page of instructions for an agent: each `AGENTS.md` of the project
 * and each specialist's file under `.ai/agents/`, the last edited first.
 */
function agentPages(base) {
  const pages = [];
  const walk = (directory, depth) => {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      const full = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        const hidden = entry.name.startsWith('.') && entry.name !== '.ai';
        if (!hidden && !SKIPPED.has(entry.name) && depth < 6) walk(full, depth + 1);
      } else if (entry.name === 'AGENTS.md') {
        pages.push(full);
      }
    }
  };
  walk(base, 0);
  pages.push(...markdownFiles(path.join(base, '.ai', 'agents')).filter((file) => path.basename(file) !== 'README.md'));
  return [...new Set(pages)]
    .map((file) => ({ file, edited: fs.statSync(file).mtimeMs }))
    .sort((left, right) => right.edited - left.edited)
    .map((page) => page.file);
}

/**
 * Shows the instructions for agents: the last one edited, or all of them, each
 * in a window of its own. Above the limit the owner chooses how many at a time.
 */
async function showAgents(base, which, asked, refresh) {
  const pages = agentPages(base);
  if (pages.length === 0) {
    vscode.window.showWarningMessage('RRFlow: this project has no AGENTS.md.');
    return 0;
  }
  if (which !== 'all') {
    await editPage(pages[0], base, refresh);
    return 1;
  }
  let size = pages.length;
  const choices = model.batchChoices(pages.length);
  if (choices.length) {
    size = model.batchSize(asked, pages.length);
    if (!size) {
      const picked = await vscode.window.showQuickPick(choices, {
        title: `RRFlow: ${pages.length} pages of instructions. How many would you like to see at a time?`,
      });
      if (!picked) return 0;
      size = picked.size;
    }
  }
  let shown = 0;
  while (shown < pages.length) {
    for (const file of pages.slice(shown, shown + size)) await editPage(file, base, refresh);
    shown = Math.min(pages.length, shown + size);
    if (shown >= pages.length) break;
    const left = pages.length - shown;
    const next = `Show the next ${Math.min(size, left)}`;
    const choice = await vscode.window.showInformationMessage(
      `RRFlow: ${shown} of ${pages.length} pages are open; ${left} left.`,
      next,
      'Stop here',
    );
    if (choice !== next) break;
  }
  return shown;
}

async function presentPage(file, base, refresh) {
  if (!file || !fs.existsSync(file)) {
    vscode.window.showWarningMessage(`RRFlow: no such page: ${file}`);
    return undefined;
  }
  let panel = panels.get(file);
  if (panel) {
    panel.reveal(undefined, true);
  } else {
    panel = vscode.window.createWebviewPanel(
      'rrflowAi.page',
      path.basename(file, '.md'),
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: false },
      { enableScripts: true, retainContextWhenHidden: true },
    );
    panels.set(file, panel);
    // A window of its own, unless the owner chose otherwise in the settings.
    const where = vscode.workspace.getConfiguration('rrflow').get('present.where', 'window');
    if (where === 'window') {
      try {
        await vscode.commands.executeCommand('workbench.action.moveEditorToNewWindow');
      } catch (error) {
        // An editor that cannot open a second window keeps the page beside.
      }
    }
    panel.onDidDispose(() => panels.delete(file));
    panel.webview.onDidReceiveMessage(async (message) => {
      if (message.type === 'answer' || message.type === 'own') {
        let words = message.answer;
        let how = 'asked as a choice';
        if (message.type === 'own') {
          words = await vscode.window.showInputBox({
            title: `Question ${message.item}`,
            prompt: 'Your answer, in your own words',
          });
          how = 'asked directly';
        }
        if (!words) return;
        try {
          const item = model
            .parseQuestionPage(fs.readFileSync(file, 'utf8'), SETTINGS)
            .items.find((candidate) => candidate.number === message.item);
          if (item && item.variant === 'setting') {
            // Only a listed value of a declared setting is written.
            const option = item.options.find((candidate) => words.startsWith(`${candidate.letter}. `));
            if (!option) throw new Error('a setting is switched by one of its buttons');
            await vscode.workspace
              .getConfiguration()
              .update(item.setting, option.value, vscode.ConfigurationTarget.Global);
          }
          const day = new Date().toISOString().slice(0, 10);
          fs.writeFileSync(
            file,
            model.answerItem(fs.readFileSync(file, 'utf8'), message.item, words, day, how),
          );
          vscode.window.showInformationMessage(`Answer recorded in ${path.basename(file)}.`);
        } catch (error) {
          vscode.window.showWarningMessage(`RRFlow: ${error.message}`);
        }
        refresh();
        await render(panel, file, base);
      } else if (message.type === 'open') {
        const target = path.resolve(path.dirname(file), message.target.split('#')[0]);
        if (!fs.existsSync(target)) return;
        if (target.endsWith('.md') && target.includes(`${path.sep}.ai${path.sep}`)) {
          await presentPage(target, base, refresh);
        } else if (fs.statSync(target).isFile()) {
          vscode.window.showTextDocument(vscode.Uri.file(target), { viewColumn: vscode.ViewColumn.One });
        }
      } else if (message.type === 'edit') {
        await editPage(file, base, refresh);
      } else if (message.type === 'openRepo') {
        const target = path.resolve(base, String(message.target));
        if (target.startsWith(base + path.sep) && fs.existsSync(target) && fs.statSync(target).isFile()) {
          vscode.window.showTextDocument(vscode.Uri.file(target), { viewColumn: vscode.ViewColumn.One });
        }
      } else if (['copyFiles', 'copyAll', 'copySection'].includes(message.type)) {
        const text = fs.readFileSync(file, 'utf8');
        const session = model.parseSession(text);
        const section = session.sections.find((candidate) => candidate.heading === message.heading);
        const value =
          message.type === 'copyFiles'
            ? session.files.join('\n')
            : message.type === 'copyAll'
              ? text
              : section
                ? `## ${section.heading}\n\n${section.text}`
                : '';
        if (!value) return;
        await vscode.env.clipboard.writeText(value);
        vscode.window.showInformationMessage('Copied.');
      } else if (message.type === 'openSelf') {
        vscode.window.showTextDocument(vscode.Uri.file(file), { viewColumn: vscode.ViewColumn.One });
      } else if (message.type === 'copyPath') {
        await vscode.env.clipboard.writeText(path.relative(base, file).replaceAll('\\', '/'));
        vscode.window.showInformationMessage('Path copied.');
      }
    });
  }
  await render(panel, file, base);
  return panel;
}

function waitingNow(base) {
  return present.waitingCount(
    markdownFiles(path.join(base, '.ai', 'questions')).map((file) => fs.readFileSync(file, 'utf8')),
  );
}

/** A page to present, picked from the plans and the question pages. */
async function pickPage(base) {
  const entries = [];
  for (const [folder, label] of [
    ['questions', 'Questions'],
    ['plans', 'Plan'],
    ['sessions', 'Session'],
    ['decisions', 'Decision'],
    ['agents', 'Agent'],
  ]) {
    for (const file of markdownFiles(path.join(base, '.ai', folder)).reverse()) {
      const text = fs.readFileSync(file, 'utf8');
      const title = model.plain((text.split(/\r?\n/).find((line) => line.startsWith('# ')) || '').slice(2));
      const waiting =
        folder === 'questions'
          ? model.parseQuestionPage(text).items.filter((item) => item.waiting).length
          : 0;
      entries.push({
        label: title || path.basename(file),
        description: `${label}${waiting ? ` · ${waiting} waiting` : ''}`,
        detail: path.relative(base, file).replaceAll('\\', '/'),
        file,
      });
    }
  }
  const picked = await vscode.window.showQuickPick(entries, {
    title: 'RRFlow: present which page?',
    matchOnDescription: true,
    matchOnDetail: true,
  });
  return picked ? picked.file : undefined;
}

/**
 * One search over everything in `.ai/`, in plain words, with what waits for
 * the owner first.
 */
async function findAnything(base, refresh) {
  const separator = (label) => ({ label, kind: vscode.QuickPickItemKind.Separator });
  const entries = [];
  const waiting = [];
  for (const file of markdownFiles(path.join(base, '.ai', 'questions')).reverse()) {
    const page = model.parseQuestionPage(fs.readFileSync(file, 'utf8'));
    for (const item of page.items.filter((candidate) => candidate.waiting)) {
      waiting.push({
        label: `$(question) ${item.title}`,
        description: `${item.mark.toLowerCase()} · waiting for your answer`,
        detail: page.title,
        file,
      });
    }
  }
  if (waiting.length) entries.push(separator('Waiting for your answer'), ...waiting);
  const groups = [
    ['plans', 'Plans', '$(checklist)'],
    ['questions', 'Question pages', '$(comment-discussion)'],
    ['sessions', 'What was done', '$(history)'],
    ['decisions', 'Decisions made', '$(law)'],
    ['agents', 'Helpers', '$(person)'],
  ];
  for (const [folder, label, glyph] of groups) {
    const files = markdownFiles(path.join(base, '.ai', folder)).reverse();
    if (!files.length) continue;
    entries.push(separator(label));
    for (const file of files) {
      const text = fs.readFileSync(file, 'utf8');
      const title = model.plain((text.split(/\r?\n/).find((line) => line.startsWith('# ')) || '').slice(2));
      entries.push({
        label: `${glyph} ${title || path.basename(file)}`,
        description: path.relative(base, file).replaceAll('\\', '/'),
        file,
      });
    }
  }
  const docs = path.join(base, '.ai', 'docs');
  if (fs.existsSync(docs)) {
    const parts = fs
      .readdirSync(docs)
      .filter((name) => fs.existsSync(path.join(docs, name, 'README.md')))
      .sort();
    if (parts.length) entries.push(separator('The parts of RRFlow'));
    for (const name of parts) {
      for (const page of ['README.md', 'boundary.md', 'status.md']) {
        const file = path.join(docs, name, page);
        if (!fs.existsSync(file)) continue;
        const what = { 'README.md': 'what it is', 'boundary.md': 'the plumbing', 'status.md': 'what is built' }[page];
        entries.push({
          label: `$(symbol-namespace) ${name}: ${what}`,
          description: path.relative(base, file).replaceAll('\\', '/'),
          file,
        });
      }
    }
  }
  const picked = await vscode.window.showQuickPick(entries, {
    title: 'RRFlow: find anything',
    placeHolder: 'Type a few letters: a question, a plan, a part of RRFlow, a day…',
    matchOnDescription: true,
    matchOnDetail: true,
  });
  if (picked && picked.file) await presentPage(picked.file, base, refresh);
}

/**
 * Bring one section of the editor, or one line of one file, in front of the
 * owner, with a sentence saying why. The section is one of a fixed list.
 */
async function pointAt(base, request) {
  const say = model.pointText(request.say);
  if (request.file) {
    const file = path.resolve(base, request.file);
    if (!file.startsWith(base + path.sep) || !fs.existsSync(file)) {
      vscode.window.showWarningMessage('RRFlow: only a file of this project can be pointed at.');
      return false;
    }
    const line = Math.max(1, Number.parseInt(request.line, 10) || 1) - 1;
    const options = vscode.Range ? { selection: new vscode.Range(line, 0, line, 0) } : undefined;
    await vscode.window.showTextDocument(vscode.Uri.file(file), options);
    if (say) vscode.window.showInformationMessage(`RRFlow: ${say}`);
    return true;
  }
  const place = Object.hasOwn(model.EDITOR_PLACES, request.place || '')
    ? model.EDITOR_PLACES[request.place]
    : undefined;
  if (!place) {
    vscode.window.showWarningMessage(
      `RRFlow: "${model.pointText(request.place)}" is not a section that can be pointed at.`,
    );
    return false;
  }
  await vscode.commands.executeCommand(place.command);
  vscode.window.showInformationMessage(`RRFlow, ${place.label}: ${say || 'look here.'}`);
  return true;
}

function activate(context) {
  const base = root();
  if (!base) return;
  const trees = {
    questions: new Tree(() => questions(base)),
    sessions: new Tree(() => sessions(base)),
    boundaries: new Tree(() => boundaries(base)),
    agents: new Tree(() => agents(base)),
    decisions: new Tree(() => decisions(base)),
  };
  const searching = search(base, context.workspaceState, () => trees.found.refresh());
  trees.found = new Tree(() => found(base, searching));
  context.subscriptions.push(searching);
  const views = {};
  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  status.command = 'rrflowAi.waiting';
  let known = waitingNow(base);
  const showStatus = () => {
    const count = waitingNow(base);
    status.text = count ? `$(question) RRFlow: ${count} waiting` : '$(check) RRFlow: nothing waiting';
    status.tooltip = count
      ? 'Questions waiting for your answer. Click to open the first.'
      : 'No question is waiting for your answer.';
    status.show();
    // The same count sits on the RRFlow icon in the side bar.
    if (views.questions) {
      views.questions.badge = count
        ? { value: count, tooltip: `${count} waiting for your answer` }
        : undefined;
    }
    return count;
  };
  showStatus();
  const refresh = () => {
    Object.values(trees).forEach((tree) => tree.refresh());
    const count = showStatus();
    // A question that was not there before is said once, with a way to it.
    if (count > known && vscode.workspace.getConfiguration('rrflow').get('notifyOnNewQuestion', true)) {
      vscode.window
        .showInformationMessage(
          `RRFlow: ${count - known} new question(s) for you (${count} waiting).`,
          'Show',
        )
        .then((choice) => {
          if (choice === 'Show') vscode.commands.executeCommand('rrflowAi.waiting');
        });
    }
    known = count;
  };
  for (const [name, tree] of Object.entries(trees)) {
    views[name] = vscode.window.createTreeView(`rrflowAi.${name}`, { treeDataProvider: tree });
    context.subscriptions.push(views[name]);
  }
  // The views exist now, so the icon can carry the count.
  showStatus();
  const watcher = vscode.workspace.createFileSystemWatcher(
    new vscode.RelativePattern(base, '.ai/**/*.{md,toml}'),
  );
  watcher.onDidChange(refresh);
  watcher.onDidCreate(refresh);
  watcher.onDidDelete(refresh);
  context.subscriptions.push(
    watcher,
    status,
    vscode.commands.registerCommand('rrflowAi.refresh', refresh),
    vscode.commands.registerCommand('rrflowAi.answer', (node) => answer(node, refresh)),
    vscode.commands.registerCommand('rrflowAi.copy', copy),
    vscode.commands.registerCommand('rrflowAi.present', async (target) => {
      const file =
        typeof target === 'string' ? target : target && target.page ? target.page : await pickPage(base);
      if (file) await presentPage(path.resolve(base, file), base, refresh);
    }),
    vscode.commands.registerCommand('rrflowAi.showAgents', async (given) => {
      if (typeof given === 'string') return showAgents(base, given, undefined, refresh);
      const picked = await vscode.window.showQuickPick(
        [
          { label: 'The one edited last', which: 'last' },
          { label: 'All of them, each in its own window', which: 'all' },
        ],
        { title: 'RRFlow: show the instructions for agents' },
      );
      return picked ? showAgents(base, picked.which, undefined, refresh) : undefined;
    }),
    vscode.commands.registerCommand('rrflowAi.code', async (given) => {
      if (typeof given === 'string') return showCode(base, given, refresh);
      const patternFile = path.join(base, '.ai', 'docs', 'pattern.toml');
      if (!fs.existsSync(patternFile)) return undefined;
      const declared = model.parsePattern(fs.readFileSync(patternFile, 'utf8')).boundaries || {};
      const picked = await vscode.window.showQuickPick(
        Object.entries(declared).map(([name, entry]) => ({
          label: entry.component || name,
          description: `${entry.code}/`,
          name,
        })),
        { title: 'RRFlow: see the code of which part?' },
      );
      return picked ? showCode(base, picked.name, refresh) : undefined;
    }),
    vscode.commands.registerCommand('rrflowAi.edit', async (given) => {
      if (typeof given === 'string') return editPage(given, base, refresh);
      const pages = [
        path.join(base, 'AGENTS.md'),
        path.join(base, '.ai', 'AGENTS.md'),
        ...markdownFiles(path.join(base, '.ai', 'plans')),
        ...markdownFiles(path.join(base, '.ai', 'agents')),
      ].filter((candidate) => fs.existsSync(candidate));
      const picked = await vscode.window.showQuickPick(
        pages.map((candidate) => ({
          label: path.relative(base, candidate).replaceAll('\\', '/'),
          file: candidate,
        })),
        { title: 'RRFlow: read and edit which page?' },
      );
      return picked ? editPage(picked.file, base, refresh) : undefined;
    }),
    vscode.commands.registerCommand('rrflowAi.point', async () => {
      const picked = await vscode.window.showQuickPick(
        Object.entries(model.EDITOR_PLACES).map(([place, entry]) => ({ label: entry.label, place })),
        { title: 'RRFlow: show me a section of the editor' },
      );
      if (picked) await pointAt(base, { place: picked.place });
    }),
    vscode.commands.registerCommand('rrflowAi.find', () => findAnything(base, refresh)),
    vscode.commands.registerCommand('rrflowAi.waiting', async () => {
      const first = markdownFiles(path.join(base, '.ai', 'questions'))
        .reverse()
        .find((file) =>
          model.parseQuestionPage(fs.readFileSync(file, 'utf8')).items.some((item) => item.waiting),
        );
      if (first) await presentPage(first, base, refresh);
      else vscode.window.showInformationMessage('RRFlow: no question is waiting for your answer.');
    }),
    // vscode://rrflow.rrflow/present?path=.ai/plans/agents-md.md
    // lets a session put a page in front of the owner from the command line.
    vscode.window.registerUriHandler({
      handleUri(uri) {
        const query = new URLSearchParams(uri.query);
        const relative = query.get('path');
        if (uri.path === '/waiting') return vscode.commands.executeCommand('rrflowAi.waiting');
        if (uri.path === '/agents') {
          return showAgents(base, query.get('which'), query.get('batch'), refresh);
        }
        if (uri.path === '/code') return showCode(base, query.get('boundary'), refresh);
        if (uri.path === '/edit') {
          return editPage(path.resolve(base, relative || 'AGENTS.md'), base, refresh);
        }
        if (uri.path === '/point') {
          return pointAt(base, {
            place: query.get('place'),
            file: query.get('file'),
            line: query.get('line'),
            say: query.get('say'),
          });
        }
        if (uri.path !== '/present' || !relative) return undefined;
        const file = path.resolve(base, relative);
        // Only a page of this repository's `.ai/` is presented.
        if (!file.startsWith(path.join(base, '.ai') + path.sep) || !file.endsWith('.md')) {
          vscode.window.showWarningMessage('RRFlow: only a page under .ai/ can be presented.');
          return undefined;
        }
        return presentPage(file, base, refresh);
      },
    }),
    vscode.commands.registerCommand('rrflowAi.viewFound', (file) => viewFound(file, base)),
    vscode.commands.registerCommand('rrflowAi.lookNow', () => searching.finish()),
    vscode.commands.registerCommand('rrflowAi.openFile', (file) =>
      vscode.window.showTextDocument(vscode.Uri.file(file)),
    ),
    vscode.commands.registerCommand('rrflowAi.openPreview', (file) =>
      vscode.commands.executeCommand('markdown.showPreview', vscode.Uri.file(file)),
    ),
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
