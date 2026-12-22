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
    workspace: {
      workspaceFolders: [{ uri: { fsPath: base } }],
      createFileSystemWatcher: () => ({
        onDidChange() {},
        onDidCreate() {},
        onDidDelete() {},
      }),
    },
    window: {
      registerTreeDataProvider: (id, provider) => {
        providers[id] = provider;
        return {};
      },
      showQuickPick: async (items) => pick(items),
      showInputBox: async () => 'typed by hand',
      showInformationMessage: (message) => shown.push(message),
      showTextDocument: () => {},
    },
    env: { clipboard: { writeText: async (text) => shown.push(text) } },
    commands: {
      registerCommand: (id, run) => {
        commands[id] = run;
        return {};
      },
      executeCommand: () => {},
    },
  };
  return { vscode, providers, commands, shown };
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
    'rrflowAi.decisions',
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
