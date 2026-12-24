// What the extension knows about the files of `.ai/` and `.ai/decisions/`.
// Pure functions over text: no editor, no file system. Tested by model.test.js.
'use strict';

const WAITING = 'waiting for your answer';
const MARKS = ['CONFLICT', 'OVERLAP', 'UNCLEAR', 'PLAN', 'MEMORY', 'SETTING'];

/**
 * A card is one thing put to the owner. Its mark names its variant: what it
 * is in plain words, and the choices it offers when the page lists none.
 */
const VARIANTS = {
  CONFLICT: { variant: 'choice', label: 'Two things disagree', options: [] },
  OVERLAP: { variant: 'choice', label: 'Two things do the same job', options: [] },
  UNCLEAR: { variant: 'choice', label: 'Nothing says which', options: [] },
  PLAN: {
    variant: 'plan',
    label: 'A plan to approve',
    options: ['Go ahead', 'Change something first', 'Not now'],
  },
  MEMORY: {
    variant: 'memory',
    label: 'Something to remember',
    options: ['Keep it', 'Keep it, reworded', 'Do not keep it'],
  },
  // Its choices are the values the setting itself allows.
  SETTING: { variant: 'setting', label: 'A setting you can switch', options: [] },
  // Made from a record of work, not written on a page; it asks nothing.
  DONE: { variant: 'done', label: 'What was done', options: [] },
};

/**
 * The choices of a setting, from its declaration in the extension's manifest:
 * each allowed value with what it means. A setting that is on or off gives
 * those two.
 */
function settingOptions(property) {
  if (!property) return [];
  const values =
    property.type === 'boolean'
      ? [
          { value: true, text: 'On' },
          { value: false, text: 'Off' },
        ]
      : (property.enum || []).map((value, index) => ({
          value,
          text: (property.enumDescriptions || [])[index] || String(value),
        }));
  return values.map((entry, index) => ({ letter: String.fromCharCode(65 + index), ...entry }));
}

/** The "what was done" card of a record of work. */
function doneCard(text) {
  const session = parseSession(text);
  const short = (heading) => {
    const section = session.sections.find((candidate) => candidate.heading === heading);
    if (!section) return [];
    return section.text
      .split(/\r?\n/)
      .filter((line) => line.startsWith('- '))
      .map((line) => plain(line.slice(2)).replace(/\[([^\]]+)\]\([^)]*\)/g, '$1'));
  };
  return {
    variant: 'done',
    mark: 'DONE',
    label: VARIANTS.DONE.label,
    title: session.title,
    files: session.files,
    sections: session.sections.map((section) => section.heading),
    proven: short('Proven'),
    notProven: short('Not proven'),
    open: short('Open'),
  };
}

/** The text after a bold lead such as `**Why:**`, or ''. */
function afterLead(line, lead) {
  return line.startsWith(lead) ? plain(line.slice(lead.length)) : '';
}

/** A card's variant, and the variant's own choices where the page gave none. */
function finishCard(item, settings) {
  const kind = VARIANTS[item.mark] || { variant: 'choice', label: '', options: [] };
  item.variant = kind.variant;
  item.label = kind.label;
  if (item.variant === 'setting') {
    // Only a setting the manifest declares can be switched, to a value it allows.
    item.options = settingOptions((settings || {})[item.setting]);
    return item;
  }
  if (item.options.length === 0) {
    item.options = kind.options.map((text, index) => ({
      letter: String.fromCharCode(65 + index),
      text,
    }));
  }
  return item;
}

/** Text with its HTML tags and Markdown emphasis removed. */
function plain(text) {
  return text
    .replace(/<[^>]+>/g, '')
    .replace(/\*\*/g, '')
    .replace(/`/g, '')
    .trim();
}

/** Every Markdown link of `text` that is a path, not a web address. */
function fileLinks(text) {
  const links = [];
  const pattern = /\[([^\]]+)\]\(([^)\s]+)\)/g;
  let match;
  while ((match = pattern.exec(text)) !== null) {
    const target = match[2].split('#')[0];
    if (target && !/^[a-z]+:/i.test(target)) {
      links.push({ label: plain(match[1]), target });
    }
  }
  return links;
}

/**
 * The items of a question page. An item starts at `## <n>. <mark> <title>`
 * and ends at the next one. Its answer is the line `**Your answer:** ...`.
 */
function parseQuestionPage(text, settings) {
  const lines = text.split(/\r?\n/);
  const title = plain((lines.find((line) => line.startsWith('# ')) || '').slice(2));
  const items = [];
  let current = null;
  lines.forEach((line, index) => {
    const head = /^## (\d+)\.\s+(.*)$/.exec(line);
    if (head) {
      const rest = plain(head[2]);
      const mark = MARKS.find((candidate) => rest.startsWith(candidate)) || '';
      current = {
        number: Number(head[1]),
        mark,
        title: rest.slice(mark.length).trim(),
        line: index,
        files: [],
        options: [],
        steps: [],
        summary: '',
        remember: '',
        why: '',
        setting: '',
        answer: '',
        answerLine: -1,
        waiting: false,
      };
      items.push(current);
      return;
    }
    if (!current) return;
    const option = /^- \*\*([A-Z])\.\s+(.*)$/.exec(line);
    if (option) {
      current.options.push({ letter: option[1], text: plain(option[2]) });
      return;
    }
    if (line.startsWith('**Your answer:**')) {
      current.answerLine = index;
      current.answer = plain(line.slice('**Your answer:**'.length));
      current.waiting = current.answer.includes(WAITING);
      return;
    }
    if (/^- .*\]\(/.test(line)) {
      current.files.push(...fileLinks(line));
      return;
    }
    const step = /^\d+\.\s+(.*)$/.exec(line);
    if (step) current.steps.push(plain(step[1]));
    current.summary = current.summary || afterLead(line, '**In plain words.**');
    current.remember = current.remember || afterLead(line, '**Remember:**');
    current.why = current.why || afterLead(line, '**Why:**');
    current.setting = current.setting || afterLead(line, '**Setting:**');
  });
  // A page with one question and no numbered heading: the whole page is it.
  if (items.length === 0) {
    const answerLine = lines.findIndex((line) => line.startsWith('**Your answer:**'));
    if (answerLine >= 0) {
      const answer = plain(lines[answerLine].slice('**Your answer:**'.length));
      const head = plain(text);
      items.push({
        number: 1,
        mark: MARKS.find((candidate) => head.includes(candidate)) || '',
        title,
        line: 0,
        files: fileLinks(text),
        options: lines
          .map((line) => /^- \*\*([A-Z])\.\s+(.*)$/.exec(line))
          .filter(Boolean)
          .map((option) => ({ letter: option[1], text: plain(option[2]) })),
        steps: [],
        summary: '',
        remember: '',
        why: '',
        setting: '',
        answer,
        answerLine,
        waiting: answer.includes(WAITING),
      });
    }
  }
  items.forEach((item) => finishCard(item, settings));
  return { title, items };
}

/**
 * The page with item `number` answered. Only that item's answer line changes,
 * and the line of the summary table that names it. An item that is already
 * answered is refused: an answer is changed by hand, with its reason.
 */
function answerItem(text, number, answer, day, how) {
  const newline = text.includes('\r\n') ? '\r\n' : '\n';
  const lines = text.split(/\r?\n/);
  const page = parseQuestionPage(text);
  const item = page.items.find((candidate) => candidate.number === number);
  if (!item || item.answerLine < 0) throw new Error(`no item ${number} with an answer line`);
  if (!item.waiting) throw new Error(`item ${number} is already answered`);
  const clean = answer.replace(/\s+/g, ' ').trim();
  if (!clean) throw new Error('an answer has words');
  const green = (words) => `<span style="color:#1a7f37"><b>${words}</b></span>`;
  lines[item.answerLine] = `**Your answer:** ${green(clean)} (${day}, ${how}).`;
  const row = lines.findIndex(
    (line) => new RegExp(`^\\|\\s*${number}\\s*\\|`).test(line) && line.includes(WAITING),
  );
  if (row >= 0) {
    const cells = lines[row].split('|');
    cells[cells.length - 2] = ` ${green(`answered ${day}`)} (${how}) `;
    lines[row] = cells.join('|');
  }
  return lines.join(newline);
}

/** The sections of a session record, by their `## ` heading. */
function parseSession(text) {
  const lines = text.split(/\r?\n/);
  const title = plain((lines.find((line) => line.startsWith('# ')) || '').slice(2));
  const sections = [];
  let current = null;
  for (const line of lines) {
    if (line.startsWith('## ')) {
      current = { heading: plain(line.slice(3)), lines: [] };
      sections.push(current);
    } else if (current) {
      current.lines.push(line);
    }
  }
  const files = [];
  for (const section of sections) {
    for (const line of section.lines) {
      if (!line.startsWith('|')) continue;
      for (const code of line.match(/`[^`]+`/g) || []) {
        const path = code.slice(1, -1);
        if (/[/.]/.test(path) && !path.includes(' ') && !files.includes(path)) files.push(path);
      }
    }
  }
  return {
    title,
    sections: sections.map((section) => ({
      heading: section.heading,
      text: section.lines.join('\n').trim(),
    })),
    files,
  };
}

/** The decision records an index lists, from its Markdown table. */
function listDecisions(indexText) {
  const decisions = [];
  for (const line of indexText.split(/\r?\n/)) {
    if (!line.startsWith('|')) continue;
    const cells = line.split('|').map((cell) => cell.trim());
    const file = /\]\((\d{4}-[^)]+\.md)\)/.exec(line);
    if (!file) continue;
    decisions.push({ title: plain(cells[1]), file: file[1], state: plain(cells[cells.length - 2]) });
  }
  return decisions;
}

/** A specialist agent's file: its title and the headings it has. */
function parseAgent(text) {
  const lines = text.split(/\r?\n/);
  return {
    title: plain((lines.find((line) => line.startsWith('# ')) || '').slice(2)),
    headings: lines.filter((line) => line.startsWith('## ')).map((line) => plain(line.slice(3))),
    lines: lines.length,
  };
}

/**
 * The pattern file: the subset of TOML it uses. Tables `[a]` and `[a.b]`,
 * and keys whose value is a string, a number or a list of strings.
 */
function parsePattern(text) {
  const pattern = {};
  let table = pattern;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const header = /^\[([^\]]+)\]$/.exec(line);
    if (header) {
      table = pattern;
      for (const part of header[1].split('.')) {
        const key = part.trim().replace(/^"|"$/g, '');
        table[key] = table[key] || {};
        table = table[key];
      }
      continue;
    }
    const pair = /^("[^"]+"|[A-Za-z0-9_-]+)\s*=\s*(.+)$/.exec(line);
    if (!pair) throw new Error(`pattern.toml: cannot read "${line}"`);
    const key = pair[1].replace(/^"|"$/g, '');
    const value = pair[2].trim();
    if (value.startsWith('[')) {
      table[key] = (value.match(/"[^"]*"/g) || []).map((item) => item.slice(1, -1));
    } else if (value.startsWith('"')) {
      table[key] = value.slice(1, value.lastIndexOf('"'));
    } else {
      table[key] = Number(value);
    }
  }
  return pattern;
}

/**
 * Each declared boundary against the pattern: which fixed files it has, which
 * it lacks, and what else is in its folder. `entries` gives the names in a
 * boundary's folder.
 */
function boundaryStates(pattern, entries) {
  const fixed = pattern.fixed || {};
  const required = fixed.required || [];
  const optional = fixed.optional || [];
  return Object.entries(pattern.boundaries || {})
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([name, entry]) => {
      const present = entries(name);
      const extra = entry.extra || [];
      return {
        name,
        component: entry.component || name,
        code: entry.code || '',
        required: required.map((file) => ({ file, present: present.includes(file) })),
        optional: optional.filter((file) => present.includes(file)),
        extra: extra.filter((file) => present.includes(file)),
        undeclared: present.filter(
          (file) => ![...required, ...optional, ...extra].includes(file),
        ),
      };
    });
}

/**
 * The sections of the editor an AI session may point the owner at. A fixed
 * list: a link from outside can name one of these and nothing else.
 */
const EDITOR_PLACES = {
  files: { label: 'Files', command: 'workbench.view.explorer' },
  search: { label: 'Search', command: 'workbench.view.search' },
  changes: { label: 'Changes (source control)', command: 'workbench.view.scm' },
  run: { label: 'Run and debug', command: 'workbench.view.debug' },
  extensions: { label: 'Extensions', command: 'workbench.view.extensions' },
  terminal: { label: 'Terminal', command: 'workbench.action.terminal.focus' },
  problems: { label: 'Problems', command: 'workbench.actions.view.problems' },
  settings: { label: 'Settings', command: 'workbench.action.openSettings' },
  commands: { label: 'All commands', command: 'workbench.action.showCommands' },
  rrflow: { label: 'RRFlow', command: 'workbench.view.extension.rrflowAi' },
};

/** What to say beside a place: plain text, one line, at most 300 characters. */
function pointText(text) {
  return String(text || '')
    .replace(/[\u0000-\u001f\u007f]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 300);
}

/** Above this many pages, the owner is asked how many to open at a time. */
const MANY_PAGES = 20;

/**
 * How to open `count` pages: nothing to ask at or under the limit; above it,
 * the sizes offered, the last being all of them at once.
 */
function batchChoices(count) {
  if (count <= MANY_PAGES) return [];
  return [
    { label: '10 at a time', size: 10 },
    { label: '5 at a time', size: 5 },
    { label: '20 at a time', size: 20 },
    { label: `All ${count} at once`, description: 'memory may be affected', size: count },
  ];
}

/** The size a link asked for: 5, 10, 20 or all; anything else is not a size. */
function batchSize(asked, count) {
  if (asked === 'all') return count;
  return ['5', '10', '20'].includes(String(asked)) ? Number(asked) : 0;
}

module.exports = {
  MANY_PAGES,
  batchChoices,
  batchSize,
  EDITOR_PLACES,
  pointText,
  parsePattern,
  boundaryStates,
  WAITING,
  MARKS,
  VARIANTS,
  settingOptions,
  doneCard,
  plain,
  fileLinks,
  parseQuestionPage,
  answerItem,
  parseSession,
  listDecisions,
  parseAgent,
};
