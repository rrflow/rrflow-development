// The editor wiring, loaded with a stand-in for the editor: every view builds
// its tree from this repository's files, and answering writes the page.
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const Module = require('node:module');

const root = path.resolve(__dirname, '..', '..');

function standIn(base, pick) {
  const providers = {};
  const commands = {};
  const shown = [];
  const panels = [];
  const state = { uri: undefined, status: undefined, settings: {}, ran: [], picks: [], views: {}, written: [] };
  class TreeItem {
    constructor(label, collapsibleState) {
      this.label = label;
      this.collapsibleState = collapsibleState;
    }
  }
  class EventEmitter {
    constructor() {
      this.event = () => {};
    }
    fire() {}
  }
  const vscode = {
    TreeItem,
    EventEmitter,
    TreeItemCollapsibleState: { None: 0, Collapsed: 1, Expanded: 2 },
    ThemeIcon: class {
      constructor(id, color) {
        this.id = id;
        this.color = color;
      }
    },
    ThemeColor: class {
      constructor(id) {
        this.id = id;
      }
    },
    MarkdownString: class {
      constructor(value) {
        this.value = value;
      }
    },
    RelativePattern: class {},
    Uri: { file: (fsPath) => ({ fsPath }) },
    ViewColumn: { One: 1, Beside: -2 },
    ConfigurationTarget: { Global: 1 },
    StatusBarAlignment: { Left: 1, Right: 2 },
    QuickPickItemKind: { Separator: -1 },
    workspace: {
      workspaceFolders: [{ uri: { fsPath: base } }],
      getConfiguration: () => ({
        get: (key, fallback) => (key in state.settings ? state.settings[key] : fallback),
        update: async (key, value, target) => state.written.push([key, value, target]),
      }),
      createFileSystemWatcher: () => ({
        onDidChange() {},
        onDidCreate() {},
        onDidDelete() {},
      }),
    },
    window: {
      createTreeView: (id, options) => {
        providers[id] = options.treeDataProvider;
        state.views[id] = { dispose() {} };
        return state.views[id];
      },
      showQuickPick: async (items) => {
        state.picks.push(items);
        return pick(items);
      },
      showInputBox: async () => 'typed by hand',
      showInformationMessage: (message, ...buttons) => {
        shown.push(message);
        return Promise.resolve(state.press ? state.press(message, buttons) : undefined);
      },
      showWarningMessage: (message) => shown.push(`warning: ${message}`),
      createStatusBarItem: () => {
        state.status = { show() {}, dispose() {} };
        return state.status;
      },
      registerUriHandler: (handler) => {
        state.uri = handler;
        return {};
      },
      createWebviewPanel: (type, title) => {
        const panel = {
          type,
          title,
          revealed: 0,
          webview: {
            html: '',
            cspSource: 'vscode-resource:',
            onDidReceiveMessage(listener) {
              panel.send = listener;
            },
            postMessage(message) {
              panel.posted = panel.posted || [];
              panel.posted.push(message);
            },
          },
          onDidDispose() {},
          reveal() {
            panel.revealed += 1;
          },
        };
        panels.push(panel);
        return panel;
      },
      showTextDocument: () => {},
    },
    env: { clipboard: { writeText: async (text) => shown.push(text) } },
    commands: {
      registerCommand: (id, run) => {
        commands[id] = run;
        return {};
      },
      executeCommand: async (id, ...rest) => {
        state.ran.push(id);
        if (id === 'markdown.api.render') return `<p>rendered ${String(rest[0]).length}</p>`;
        return commands[id] ? commands[id](...rest) : undefined;
      },
    },
  };
  return { vscode, providers, commands, shown, panels, state };
}

function load(vscode) {
  const original = Module._load;
  Module._load = (request, ...rest) => (request === 'vscode' ? vscode : original(request, ...rest));
  try {
    delete require.cache[require.resolve('./extension.js')];
    return require('./extension.js');
  } finally {
    Module._load = original;
  }
}

test('every view builds from the files of this repository', () => {
  const { vscode, providers } = standIn(root, () => undefined);
  load(vscode).activate({ subscriptions: [] });
  assert.deepEqual(Object.keys(providers).sort(), [
    'rrflowAi.agents',
    'rrflowAi.boundaries',
    'rrflowAi.decisions',
    'rrflowAi.found',
    'rrflowAi.questions',
    'rrflowAi.sessions',
  ]);
  const pages = providers['rrflowAi.questions'].getChildren();
  assert.ok(pages.length >= 4);
  const items = pages.flatMap((page) => providers['rrflowAi.questions'].getChildren(page));
  assert.ok(items.every((item) => /^rrflowAi\.(waiting|answered)$/.test(item.contextValue)));
  const waiting = items.find((item) => item.contextValue === 'rrflowAi.waiting');
  if (waiting) assert.match(waiting.iconPath.color.id, /^charts\./, 'a waiting item has its colour');
  const sessions = providers['rrflowAi.sessions'].getChildren();
  assert.ok(sessions.length >= 3);
  const parts = providers['rrflowAi.sessions'].getChildren(sessions[0]);
  assert.equal(parts.at(-1).label, 'Files that matter');
  assert.ok(providers['rrflowAi.sessions'].getChildren(parts.at(-1)).length > 0);
  assert.ok(providers['rrflowAi.decisions'].getChildren().length >= 9);
  assert.ok(providers['rrflowAi.agents'].getChildren().length >= 1);
  const shown = providers['rrflowAi.boundaries'].getChildren();
  assert.match(shown[0].label, /pattern/);
  const database = shown.find((node) => node.label === 'rrflowDB');
  assert.ok(database, 'rrflowDB is a boundary');
  const inside = providers['rrflowAi.boundaries'].getChildren(database);
  assert.deepEqual(
    inside.slice(0, 3).map((node) => [node.label, node.iconPath.id]),
    [
      ['README.md', 'pass-filled'],
      ['boundary.md', 'pass-filled'],
      ['status.md', 'pass-filled'],
    ],
  );
  // Every research record of the boundary is listed, however many there are.
  const records = fs
    .readdirSync(path.join(__dirname, '..', 'docs', 'rrflowdb', 'research'))
    .filter((name) => name.endsWith('.md') && name !== 'README.md');
  assert.ok(records.length >= 2);
  const research = inside.find((node) => node.label === 'research/');
  assert.deepEqual(research.children.map((node) => node.label).sort(), records.sort());
  assert.equal(inside.at(-1).label, 'code: rrflow/db/');
});

test('answering a question by choice writes it into a copy of the page', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  fs.mkdirSync(path.join(base, '.ai', 'questions'), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  const page = path.join(base, '.ai', 'questions', '2026-12-22-test.md');
  fs.writeFileSync(
    page,
    [
      '# Questions for the owner: a test',
      '',
      '## 1. <span><b>CONFLICT</b></span> Two rules',
      '',
      '- **A. The first.**',
      '- **B. The second.**',
      '',
      '**Your answer:** <span><b>waiting for your answer</b></span>',
      '',
    ].join('\n'),
  );
  const { vscode, providers, commands, shown } = standIn(base, (items) => items[1]);
  load(vscode).activate({ subscriptions: [] });
  const tree = providers['rrflowAi.questions'];
  const [node] = tree.getChildren(tree.getChildren()[0]);
  assert.equal(node.contextValue, 'rrflowAi.waiting');
  await commands['rrflowAi.answer'](node);
  const written = fs.readFileSync(page, 'utf8');
  assert.match(written, /\*\*Your answer:\*\* .*B\. The second\..*asked as a choice/);
  assert.ok(shown.some((message) => message.includes('Answer recorded')));
  const [after] = tree.getChildren(tree.getChildren()[0]);
  assert.equal(after.contextValue, 'rrflowAi.answered');
  fs.rmSync(base, { recursive: true, force: true });
});

test('a page is presented in a panel, answered from it, and reached by a link', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  fs.mkdirSync(path.join(base, '.ai', 'questions'), { recursive: true });
  fs.mkdirSync(path.join(base, '.ai', 'plans'), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  fs.writeFileSync(path.join(base, '.ai', 'plans', 'a-plan.md'), '# Plan: a test\n');
  const page = path.join(base, '.ai', 'questions', '2026-12-22-test.md');
  fs.writeFileSync(
    page,
    [
      '# Questions for the owner: a test',
      '',
      '## 1. <span><b>OVERLAP</b></span> Two records',
      '',
      '- **A. Keep both.**',
      '- **B. Keep one.**',
      '',
      '**Your answer:** <span><b>waiting for your answer</b></span>',
      '',
    ].join('\n'),
  );
  const { vscode, commands, shown, panels, state } = standIn(base, () => undefined);
  load(vscode).activate({ subscriptions: [] });
  assert.match(state.status.text, /1 waiting/);

  await commands['rrflowAi.waiting']();
  assert.equal(panels.length, 1);
  assert.match(panels[0].webview.html, /1 waiting for your answer/);
  assert.match(panels[0].webview.html, /rendered \d+/);

  // The owner clicks option B in the panel.
  await panels[0].send({ type: 'answer', item: 1, answer: 'B. Keep one.' });
  assert.match(fs.readFileSync(page, 'utf8'), /\*\*Your answer:\*\* .*B\. Keep one\..*asked as a choice/);
  assert.doesNotMatch(panels[0].webview.html, /class="card"/, 'the panel shows it answered');
  assert.match(state.status.text, /nothing waiting/);
  assert.ok(shown.some((message) => String(message).includes('Answer recorded')));

  // A session puts a plan in front of the owner by a link; a path outside
  // `.ai/` is refused.
  await state.uri.handleUri({ path: '/present', query: 'path=.ai/plans/a-plan.md' });
  assert.equal(panels.length, 2);
  assert.equal(panels[1].title, 'a-plan');
  await state.uri.handleUri({ path: '/present', query: 'path=../outside.md' });
  await state.uri.handleUri({ path: '/present', query: 'path=.ai/README.txt' });
  assert.equal(panels.length, 2);
  assert.ok(shown.some((message) => String(message).includes('only a page under .ai/')));

  // Presenting the same page again brings its panel forward.
  await commands['rrflowAi.present'](page);
  assert.equal(panels.length, 2);
  assert.equal(panels[0].revealed, 1);
  fs.rmSync(base, { recursive: true, force: true });
});

test('a page opens in a window of its own unless the owner chose beside, and anything is found from one search', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  for (const folder of ['questions', 'plans', 'docs/alpha']) {
    fs.mkdirSync(path.join(base, '.ai', folder), { recursive: true });
  }
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  fs.writeFileSync(path.join(base, '.ai', 'plans', 'a-plan.md'), '# Plan: a test\n');
  fs.writeFileSync(path.join(base, '.ai', 'docs', 'alpha', 'README.md'), '# Alpha\n');
  fs.writeFileSync(
    path.join(base, '.ai', 'questions', '2026-12-23-test.md'),
    '# Questions for the owner: a test\n\n## 1. <span><b>UNCLEAR</b></span> A phrase\n\n**Your answer:** <span><b>waiting for your answer</b></span>\n',
  );
  const moved = () => state.ran.filter((id) => id === 'workbench.action.moveEditorToNewWindow').length;
  const { vscode, commands, panels, state } = standIn(base, (items) =>
    items.find((item) => item.file && item.file.endsWith('a-plan.md')),
  );
  load(vscode).activate({ subscriptions: [] });

  // The search lists what waits first, under its own heading, then the rest.
  await commands['rrflowAi.find']();
  const listed = state.picks.at(-1);
  assert.equal(listed[0].label, 'Waiting for your answer');
  assert.match(listed[1].label, /A phrase/);
  assert.ok(listed.some((item) => item.label === 'The parts of RRFlow'));
  assert.ok(listed.some((item) => /alpha: what it is/.test(item.label || '')));
  assert.equal(panels.length, 1, 'the picked plan is presented');
  assert.equal(moved(), 1, 'in a window of its own');

  state.settings['present.where'] = 'beside';
  await commands['rrflowAi.waiting']();
  assert.equal(panels.length, 2);
  assert.equal(moved(), 1, 'beside, when the owner chose so');
  fs.rmSync(base, { recursive: true, force: true });
});

test('a session points the owner at a listed section or a file of the project, and at nothing else', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  fs.mkdirSync(path.join(base, '.ai'), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  const { vscode, state, shown } = standIn(base);
  load(vscode).activate({ subscriptions: [] });

  assert.equal(await state.uri.handleUri({ path: '/point', query: 'place=changes&say=Two%20files%0Achanged' }), true);
  assert.ok(state.ran.includes('workbench.view.scm'));
  assert.equal(shown.at(-1), 'RRFlow, Changes (source control): Two files changed');

  const before = state.ran.length;
  assert.equal(await state.uri.handleUri({ path: '/point', query: 'place=workbench.action.closeWindow' }), false);
  assert.equal(await state.uri.handleUri({ path: '/point', query: 'place=constructor' }), false);
  assert.equal(state.ran.length, before, 'nothing ran for a section that is not listed');
  assert.match(shown.at(-1), /^warning: .*not a section/);

  assert.equal(await state.uri.handleUri({ path: '/point', query: 'file=.ai/README.md&line=1&say=here' }), true);
  assert.equal(await state.uri.handleUri({ path: '/point', query: 'file=../outside.txt' }), false);
  fs.rmSync(base, { recursive: true, force: true });
});

test('the icon carries the count, a setting card switches only a declared setting, and a record of work copies', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  for (const folder of ['questions', 'sessions']) fs.mkdirSync(path.join(base, '.ai', folder), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  const waiting = '<span><b>waiting for your answer</b></span>';
  const page = path.join(base, '.ai', 'questions', '2026-12-23-set.md');
  fs.writeFileSync(
    page,
    [
      '# Settings',
      '',
      '## 1. <span><b>SETTING</b></span> Where a page opens',
      '',
      '**Setting:** `rrflow.present.where`',
      '',
      `**Your answer:** ${waiting}`,
      '',
      '## 2. <span><b>SETTING</b></span> Something else',
      '',
      '**Setting:** `editor.fontSize`',
      '',
      `**Your answer:** ${waiting}`,
      '',
    ].join('\n'),
  );
  const record = path.join(base, '.ai', 'sessions', '2026-12-23-x.md');
  fs.writeFileSync(
    record,
    '# 2026-12-23: a day\n\n## Changed\n\n| What | Files |\n|---|---|\n| one | `.ai/README.md` |\n\n## Proven\n\n- The check passed.\n\n## Open\n\n- One thing.\n',
  );
  const { vscode, panels, state, shown } = standIn(base);
  load(vscode).activate({ subscriptions: [] });
  assert.deepEqual(state.views['rrflowAi.questions'].badge.value, 2, 'the icon carries the count');

  await state.uri.handleUri({ path: '/present', query: 'path=.ai/questions/2026-12-23-set.md' });
  const panel = panels.at(-1);
  assert.match(panel.webview.html, /A setting you can switch[\s\S]*data-answer="B\. A panel beside what is open in the editor"/);
  assert.match(panel.webview.html, /editor\.fontSize<\/code> is not a setting of this plugin/);

  await panel.send({ type: 'answer', item: 1, answer: 'B. A panel beside what is open in the editor' });
  assert.deepEqual(state.written, [['rrflow.present.where', 'beside', 1]]);
  assert.match(fs.readFileSync(page, 'utf8'), /\*\*Your answer:\*\* .*B\. A panel beside/);
  await panel.send({ type: 'answer', item: 2, answer: 'A. 40' });
  assert.equal(state.written.length, 1, 'a setting that is not this plugin\'s is never written');
  assert.match(shown.at(-1), /^warning: /);
  assert.equal(state.views['rrflowAi.questions'].badge.value, 1);

  await state.uri.handleUri({ path: '/present', query: 'path=.ai/sessions/2026-12-23-x.md' });
  const done = panels.at(-1);
  assert.match(done.webview.html, /class="card done"[\s\S]*What was done[\s\S]*Shown to work[\s\S]*The check passed\.[\s\S]*Still open[\s\S]*One thing\./);
  await done.send({ type: 'copyFiles' });
  assert.equal(shown.at(-2), '.ai/README.md');
  await done.send({ type: 'copySection', heading: 'Open' });
  assert.equal(shown.at(-2), '## Open\n\n- One thing.');
  fs.rmSync(base, { recursive: true, force: true });
});

test('the instructions open in a window of their own, an entry is saved to the file, and the change is recorded and sent', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  fs.mkdirSync(path.join(base, '.ai'), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  fs.writeFileSync(path.join(base, 'notes.md'), '# not instructions\n');
  const file = path.join(base, 'AGENTS.md');
  fs.writeFileSync(file, '# Instructions\n\n## Never\n\n- Force push. [Rule](docs/ci.md)\n- Park work.\n');
  const { vscode, panels, state, shown } = standIn(base);
  load(vscode).activate({ subscriptions: [] });

  await state.uri.handleUri({ path: '/edit', query: 'path=notes.md' });
  await state.uri.handleUri({ path: '/edit', query: 'path=../outside/AGENTS.md' });
  assert.equal(panels.length, 0, 'only instructions are opened');
  assert.match(shown.at(-1), /^warning: .*only AGENTS\.md/);

  await state.uri.handleUri({ path: '/edit', query: '' });
  const panel = panels.at(-1);
  assert.equal(panel.type, 'rrflowAi.edit');
  assert.ok(state.ran.includes('workbench.action.moveEditorToNewWindow'), 'in a window of its own');
  assert.match(panel.webview.html, /6 lines: under the 150 to 175/);
  assert.match(panel.webview.html, /1 link\(s\) lead nowhere/);

  await panel.send({ type: 'saveEntry', start: 5, end: 5, was: '- Park work.', text: '- Park no work outside a branch.\n' });
  assert.equal(
    fs.readFileSync(file, 'utf8'),
    '# Instructions\n\n## Never\n\n- Force push. [Rule](docs/ci.md)\n- Park no work outside a branch.\n',
  );
  const day = new Date().toISOString().slice(0, 10);
  const log = path.join(base, '.ai', 'chats', `edits-${day}.md`);
  assert.match(fs.readFileSync(log, 'utf8'), /edited AGENTS\.md\n\nUnder "Never"\.\n\nWas:\n\n    - Park work\.\n\nNow:\n\n    - Park no work outside a branch\./);
  assert.match(panel.webview.html, /1 change\(s\) saved here/);

  // An entry that moved since it was shown is refused, and the file is as it was.
  await panel.send({ type: 'saveEntry', start: 5, end: 5, was: '- Park work.', text: '- x' });
  assert.match(shown.at(-1), /^warning: .*changed since/);
  assert.match(fs.readFileSync(file, 'utf8'), /Park no work outside a branch/);

  await panel.send({ type: 'send' });
  assert.match(fs.readFileSync(log, 'utf8'), /sent AGENTS\.md: 1 change\(s\)/);
  assert.ok(shown.some((text) => /^I changed AGENTS\.md in the RRFlow plugin \(1 change\(s\)\)\. What I changed is in \.ai\/chats\/edits-/.test(text)));
  assert.match(panel.webview.html, /0 change\(s\) saved here/);
  fs.rmSync(base, { recursive: true, force: true });
});

test('the code of a declared part opens in a window of its own, and a file is read only when it is opened', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  fs.mkdirSync(path.join(base, '.ai', 'docs', 'alpha'), { recursive: true });
  fs.mkdirSync(path.join(base, 'parts', 'alpha', 'src'), { recursive: true });
  fs.mkdirSync(path.join(base, 'parts', 'alpha', 'target'), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  fs.writeFileSync(path.join(base, '.ai', 'docs', 'alpha', 'README.md'), '# Alpha\n');
  fs.writeFileSync(
    path.join(base, '.ai', 'docs', 'pattern.toml'),
    '[fixed]\nrequired = ["README.md"]\noptional = []\n[boundaries.alpha]\ncode = "parts/alpha"\ncomponent = "rrflowAlpha"\n',
  );
  fs.writeFileSync(path.join(base, 'parts', 'alpha', 'Cargo.toml'), '[package]\n');
  fs.writeFileSync(path.join(base, 'parts', 'alpha', 'target', 'built.rs'), 'fn built() {}\n');
  fs.writeFileSync(
    path.join(base, 'parts', 'alpha', 'src', 'merge.rs'),
    '//! Brings a branch back.\n\n/// Merges one branch.\npub fn merge() {\n    let secret = "<b>";\n}\n',
  );
  const { vscode, panels, state, shown } = standIn(base);
  load(vscode).activate({ subscriptions: [] });

  await state.uri.handleUri({ path: '/code', query: 'boundary=../../etc' });
  assert.equal(panels.length, 0);
  assert.match(shown.at(-1), /^warning: .*not a part of RRFlow/);

  await state.uri.handleUri({ path: '/code', query: 'boundary=alpha' });
  const panel = panels.at(-1);
  assert.equal(panel.type, 'rrflowAi.code');
  assert.ok(state.ran.includes('workbench.action.moveEditorToNewWindow'));
  assert.match(panel.webview.html, /rrflowAlpha/);
  assert.match(panel.webview.html, /data-load="src\/merge\.rs"[\s\S]*Brings a branch back\./);
  assert.match(panel.webview.html, /data-present="\.ai\/docs\/alpha\/README\.md"/);
  assert.doesNotMatch(panel.webview.html, /built\.rs/, 'what the build made is not shown');
  assert.doesNotMatch(panel.webview.html, /Merges one branch/, 'the inside of a file is not sent with the page');

  await panel.send({ type: 'file', id: 'a', file: 'src/merge.rs' });
  assert.match(panel.posted.at(-1).html, /Merges one branch\.[\s\S]*line 4/);
  await panel.send({ type: 'lines', id: 'b', file: 'src/merge.rs', from: 4, to: 6 });
  assert.match(panel.posted.at(-1).html, /let secret = &quot;&lt;b&gt;&quot;;/);
  const before = panel.posted.length;
  await panel.send({ type: 'file', id: 'c', file: '../../.ai/README.md' });
  await panel.send({ type: 'file', id: 'd', file: 'target/built.rs' });
  assert.equal(panel.posted.length, before, 'a file that was not listed is never read');
  fs.rmSync(base, { recursive: true, force: true });
});

test('show agents opens the one edited last; all of them are opened in the batches the owner picks', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-ai-'));
  fs.mkdirSync(path.join(base, '.ai', 'agents'), { recursive: true });
  fs.writeFileSync(path.join(base, '.ai', 'README.md'), '# .ai\n');
  fs.writeFileSync(path.join(base, 'AGENTS.md'), '# Root\n\n- One.\n');
  fs.writeFileSync(path.join(base, '.ai', 'agents', 'warden.md'), '# Warden\n\n- Two.\n');
  for (let part = 0; part < 21; part += 1) {
    fs.mkdirSync(path.join(base, 'parts', `p${part}`, 'target'), { recursive: true });
    fs.writeFileSync(path.join(base, 'parts', `p${part}`, 'AGENTS.md'), `# Part ${part}\n\n- Rule.\n`);
    fs.writeFileSync(path.join(base, 'parts', `p${part}`, 'target', 'AGENTS.md'), '# built\n');
  }
  const old = new Date('2026-01-01T00:00:00Z');
  const walk = (directory) => {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      const full = path.join(directory, entry.name);
      if (entry.isDirectory()) walk(full);
      else fs.utimesSync(full, old, old);
    }
  };
  walk(base);
  const latest = path.join(base, 'parts', 'p7', 'AGENTS.md');
  fs.utimesSync(latest, new Date('2026-12-24T00:00:00Z'), new Date('2026-12-24T00:00:00Z'));

  const { vscode, panels, state, shown } = standIn(base, (items) => items.find((item) => item.size === 5));
  load(vscode).activate({ subscriptions: [] });

  assert.equal(await state.uri.handleUri({ path: '/agents', query: '' }), 1);
  assert.equal(panels.length, 1);
  assert.match(panels[0].webview.html, /Part 7/, 'the one edited last');

  // 23 pages: over the limit, so the owner is asked; the stand-in picks 5 and presses "next" once.
  let pressed = 0;
  state.press = (message, buttons) => (pressed++ === 0 ? buttons[0] : buttons[1]);
  assert.equal(await state.uri.handleUri({ path: '/agents', query: 'which=all' }), 10);
  const asked = state.picks.at(-1);
  assert.deepEqual(asked.map((item) => item.label), ['10 at a time', '5 at a time', '20 at a time', 'All 23 at once']);
  assert.equal(asked.at(-1).description, 'memory may be affected');
  assert.ok(shown.includes('RRFlow: 5 of 23 pages are open; 18 left.'));
  assert.ok(shown.includes('RRFlow: 10 of 23 pages are open; 13 left.'));
  assert.equal(panels.length, 10, 'p7 was open already; nine more windows');

  // A link that names the size asks nothing.
  const questions = state.picks.length;
  assert.equal(await state.uri.handleUri({ path: '/agents', query: 'which=all&batch=all' }), 23);
  assert.equal(state.picks.length, questions);
  assert.equal(panels.length, 23, 'every page once; what the build made is not one');
  fs.rmSync(base, { recursive: true, force: true });
});

test('instruction files are found in the obvious places at once, and each opens in a window of its own', async () => {
  const { vscode, providers, commands, panels, shown } = standIn(root, () => undefined);
  load(vscode).activate({ subscriptions: [] });
  const [strayGroup, expected, templates, status] = providers['rrflowAi.found'].getChildren();
  assert.equal(strayGroup.label, 'Possible strays');
  assert.equal(templates.label, 'Templates');
  const labels = expected.children.map((node) => node.label);
  for (const file of ['AGENTS.md', 'CLAUDE.md', 'GEMINI.md', '.ai/AGENTS.md', '.claude/commands/clyffy.md']) {
    assert.ok(labels.includes(file), `${file} is listed where instructions are expected`);
  }
  assert.match(status.label, /^Still looking: /);
  const top = expected.children.find((node) => node.label === 'AGENTS.md');
  assert.equal(top.description, 'read by any AI agent');
  assert.equal(top.command.command, 'rrflowAi.viewFound');
  const panel = await commands['rrflowAi.viewFound'](top.command.arguments[0]);
  assert.equal(panels.at(-1), panel);
  assert.ok(panel.webview.html.includes('read by any AI agent'));
  assert.ok(panel.webview.html.includes('would govern the whole project'));
  assert.ok(panel.webview.html.includes('RRFlow engineering instructions'));
  assert.ok(panel.webview.html.includes('Read and edit in parts'));
  // Asking for the same file again brings its window forward; it does not open a second.
  await commands['rrflowAi.viewFound'](top.command.arguments[0]);
  assert.equal(panels.filter((candidate) => candidate.type === 'rrflowAi.found').length, 1);
  assert.equal(panel.revealed, 1);
  // A file that is not instructions is not shown here.
  await commands['rrflowAi.viewFound'](path.join(root, 'Cargo.toml'));
  assert.ok(shown.at(-1).startsWith('warning: RRFlow: only an instruction file or a template'));
});

test('looking through everything now walks the project to its end and lists what it found', async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'rrflow-found-'));
  const write = (relative, text) => {
    fs.mkdirSync(path.dirname(path.join(base, relative)), { recursive: true });
    fs.writeFileSync(path.join(base, relative), text);
  };
  write('.ai/README.md', '# .ai\n');
  write('AGENTS.md', '# Top\n');
  write('services/billing/old/CLAUDE.md', 'Always deploy on Friday.\n');
  write('services/billing/node_modules/pkg/AGENTS.md', 'not ours\n');
  write('docs/templates/journal.md', '# Journal\n');
  const remembered = {};
  const { vscode, providers, commands } = standIn(base, () => undefined);
  load(vscode).activate({
    subscriptions: [],
    workspaceState: { get: (key) => remembered[key], update: (key, value) => (remembered[key] = value) },
  });
  const before = providers['rrflowAi.found'].getChildren();
  assert.deepEqual(before[0].children, [], 'the deep stray is not in an obvious place');
  await commands['rrflowAi.lookNow']();
  const [strayGroup, expected, templates, status] = providers['rrflowAi.found'].getChildren();
  assert.deepEqual(strayGroup.children.map((node) => [node.label, node.description]), [
    ['services/billing/old/CLAUDE.md', 'read by Claude'],
  ]);
  assert.match(strayGroup.children[0].tooltip, /would govern services\/billing\/old\/$/);
  assert.deepEqual(expected.children.map((node) => node.label), ['AGENTS.md']);
  assert.deepEqual(templates.children.map((node) => node.label), ['docs/templates/journal.md']);
  assert.match(status.label, /^Looked through all \d+ folders at /);
  assert.deepEqual(Object.keys(remembered['rrflowAi.found']).sort(), [
    'AGENTS.md',
    'docs/templates/journal.md',
    'services/billing/old/CLAUDE.md',
  ]);
  fs.rmSync(base, { recursive: true, force: true });
});
