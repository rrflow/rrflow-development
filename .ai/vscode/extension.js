// Wires model.js to the editor. No logic of its own: what a page means is in
// model.js, where it is tested without the editor.
'use strict';

const vscode = require('vscode');
const fs = require('node:fs');
const path = require('node:path');
const model = require('./model.js');

const COLOURS = { CONFLICT: 'charts.red', OVERLAP: 'charts.orange', UNCLEAR: 'charts.blue' };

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
        node.command = {
          command: 'rrflowAi.openPreview',
          title: 'Open',
          arguments: [file],
        };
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

function decisions(base) {
  const index = path.join(base, 'docs', 'decisions', 'README.md');
  if (!fs.existsSync(index)) return [];
  return model.listDecisions(fs.readFileSync(index, 'utf8')).map((decision) => {
    const file = path.join(base, 'docs', 'decisions', decision.file);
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

function activate(context) {
  const base = root();
  if (!base) return;
  const trees = {
    questions: new Tree(() => questions(base)),
    sessions: new Tree(() => sessions(base)),
    agents: new Tree(() => agents(base)),
    decisions: new Tree(() => decisions(base)),
  };
  const refresh = () => Object.values(trees).forEach((tree) => tree.refresh());
  for (const [name, tree] of Object.entries(trees)) {
    context.subscriptions.push(vscode.window.registerTreeDataProvider(`rrflowAi.${name}`, tree));
  }
  const watcher = vscode.workspace.createFileSystemWatcher(
    new vscode.RelativePattern(base, '{.ai,docs/decisions}/**/*.md'),
  );
  watcher.onDidChange(refresh);
  watcher.onDidCreate(refresh);
  watcher.onDidDelete(refresh);
  context.subscriptions.push(
    watcher,
    vscode.commands.registerCommand('rrflowAi.refresh', refresh),
    vscode.commands.registerCommand('rrflowAi.answer', (node) => answer(node, refresh)),
    vscode.commands.registerCommand('rrflowAi.copy', copy),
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
