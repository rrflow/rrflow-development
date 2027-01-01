// Tests for the client-tool workflow scripts under .claude/workflows/.
//
// A workflow script runs inside an AI client, which supplies `args`, `agent`,
// `parallel`, `pipeline`, `phase`, `log`, `budget` and `workflow`. These tests
// run each script with stand-ins for those, so that its control flow is
// exercised without starting a session: node --test scripts/dev/
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..')
const folder = join(root, '.claude', 'workflows')
const scripts = readdirSync(folder).filter(name => name.endsWith('.js'))

/** The script's text as the body of an async function, and its `meta` value. */
function load(name) {
  const text = readFileSync(join(folder, name), 'utf8')
  assert.match(text, /^export const meta = \{/, `${name} must begin with its meta block`)
  const body = text.replace('export const meta', 'const meta')
  const run = new Function('args', 'agent', 'parallel', 'pipeline', 'phase', 'log', 'budget', 'workflow',
    `return (async () => {${body}\n})()`)
  // The meta block alone, evaluated with nothing in scope: it must be a literal.
  const end = text.indexOf('\n}\n')
  const meta = new Function(`"use strict"; return (${text.slice('export const meta = '.length, end + 2)})`)()
  return { text, run, meta }
}

/** Stand-ins that record every call and answer in the shape each stage asks for. */
function harness(answer) {
  const calls = []
  const logs = []
  const phases = []
  const agent = async (prompt, opts) => {
    calls.push({ prompt, opts })
    return answer(prompt, opts)
  }
  const parallel = async thunks => Promise.all(thunks.map(thunk => thunk().catch(() => null)))
  const pipeline = async (items, ...stages) => Promise.all(items.map(async (item, index) => {
    let value = item
    try {
      for (const stage of stages) value = await stage(value, item, index)
      return value
    } catch {
      return null
    }
  }))
  return { calls, logs, phases, agent, parallel, pipeline, phase: title => phases.push(title), log: line => logs.push(line) }
}

test('every workflow script parses and declares a literal meta block', () => {
  assert.ok(scripts.length > 0, 'no workflow script found')
  for (const name of scripts) {
    const { meta } = load(name)
    assert.equal(typeof meta.name, 'string')
    assert.equal(`${meta.name}.js`, name, 'a script is named for its meta.name')
    assert.equal(typeof meta.description, 'string')
    for (const entry of meta.phases ?? []) assert.equal(typeof entry.title, 'string')
  }
})

test('no workflow script carries an unfinished marker or reads the clock', () => {
  for (const name of scripts) {
    const { text } = load(name)
    assert.doesNotMatch(text, /\b(TODO|FIXME|XXX)\b/, name)
    assert.doesNotMatch(text, /Date\.now\(|Math\.random\(|new Date\(\)/, `${name}: a run must be resumable`)
  }
})

/** Stands for the requester's own words: only the capture stage may receive it. */
const RAW = 'raw-words-of-the-requester-7f3a'

const captureAnswer = {
  read: ['.ai/agents/intake.md'],
  requirement: 'the requirement', acceptance: ['observable'], constraints: ['a constraint'], readings: ['a reading'],
  decisions: [
    { id: 'one', title: 'First', question: 'which?', single_path: false,
      avenues: [{ id: 'a', title: 'A', summary: 's' }, { id: 'b', title: 'B', summary: 's' }],
      research_questions: ['from capture'], repo_pointers: [] },
    { id: 'two', title: 'Second', question: 'which?', single_path: true,
      avenues: [{ id: 'a', title: 'A', summary: 's' }], research_questions: [] },
  ],
}

function researchAnswers(_prompt, opts) {
  const label = opts.label
  if (label === 'capture') return captureAnswer
  if (label.startsWith('research:')) {
    return { lens: label, avenues: [{ id: 'a', verdict: 'v', evidence: [{ claim: 'c', source: 's', verified: true }], risks: [], direction: 'steady' }], ranking: ['a', 'b'], not_checked: ['x'] }
  }
  if (label.startsWith('collapse:')) {
    return { options: [{ rank: 1, id: 'a', title: 'A', why: 'w', trend: 't', supported_by: ['fit'], first_step: 'f' }], agreement: [], disagreement: [], unverified: [], key_claims: [{ id: 'k1', claim: 'c', source: 's' }], fold_back: 'short' }
  }
  if (label.startsWith('verify:')) return { verdicts: [{ claim_id: 'k1', verdict: 'confirmed', evidence: 'e' }], ranking_holds: true }
  if (label === 'synthesis') return { route: [], conflicts: [], measurements: [], not_recommended: [], for_the_owner: [], fold_back: 'short' }
  if (label === 'critic') return { missing: [], overreach: [], verdict: 'nothing missing' }
  throw new Error(`unexpected stage ${label}`)
}

test('capture-research-collapse: a request is required', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness(researchAnswers)
  await assert.rejects(run({}, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null), /args\.request is required/)
  assert.equal(h.calls.length, 0)
})

test('capture-research-collapse: capture, three lenses, collapse, verify, synthesis and critic', async () => {
  const { run, meta } = load('capture-research-collapse.js')
  const h = harness(researchAnswers)
  const result = await run(
    { request: RAW, date: '2026-12-31', rules: ['run no build', 'open nothing under target'],
      synthesis_brief: 'state the defaults',
      decisions: [{ id: 'one', repo_pointers: ['src/place.rs'], research_questions: ['from seed'] }] },
    h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)

  const labels = h.calls.map(call => call.opts.label)
  assert.deepEqual(labels, ['capture', 'research:one:fit', 'research:one:primary-sources', 'research:one:trend',
    'collapse:one', 'verify:one', 'synthesis', 'critic'])

  // The capture stage runs as the intake specialist and restates none of its rules.
  const capture = h.calls[0]
  assert.equal(capture.opts.agentType, 'intake')
  assert.doesNotMatch(capture.prompt, /\.ai\/agents\/intake\.md/)
  assert.ok(capture.prompt.includes(RAW))

  // A decision with one sensible path is not researched, and the log says so.
  assert.ok(h.logs.some(line => line.startsWith('two: one sensible path')))
  assert.equal(result.decisions.length, 2)
  assert.deepEqual(result.decisions[1].research, [])

  // Seeds and capture are merged by id.
  const first = result.decisions[0].decision
  assert.deepEqual(first.repo_pointers, ['src/place.rs'])
  assert.deepEqual(first.research_questions, ['from capture', 'from seed'])

  // A run's rules reach every researcher and the verifier as one bullet each.
  for (const call of h.calls.filter(c => /^(research|verify):/.test(c.opts.label))) {
    assert.match(call.prompt, /\n- This is research: you change nothing\.\n- /)
    assert.match(call.prompt, /\n- run no build\n- open nothing under target\n/)
  }
  // The researchers never see the request itself.
  for (const call of h.calls.filter(c => c.opts.label !== 'capture')) assert.ok(!call.prompt.includes(RAW), `${call.opts.label} was given the raw request`)

  // The run's brief reaches the synthesis, and every declared phase is used.
  assert.match(h.calls.find(c => c.opts.label === 'synthesis').prompt, /state the defaults/)
  const used = new Set(h.calls.map(call => call.opts.phase))
  for (const entry of meta.phases) assert.ok(used.has(entry.title), `phase ${entry.title} is declared and unused`)
  assert.equal(result.synthesis.fold_back, 'short')
  assert.equal(result.critic.verdict, 'nothing missing')
})

test('capture-research-collapse: rules as one string, a plain capture session, and no verification', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness(researchAnswers)
  const result = await run(
    { request: 'the request', rules: 'one rule', capture_agent_type: '', verify: false, synthesize: false },
    h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  const capture = h.calls[0]
  assert.equal(capture.opts.agentType, undefined)
  assert.match(capture.prompt, /Work as the specialist described in the file \.ai\/agents\/intake\.md/)
  assert.match(h.calls.find(c => c.opts.label === 'research:one:fit').prompt, /\n- one rule\n/)
  assert.ok(!h.calls.some(c => c.opts.label.startsWith('verify:')))
  assert.equal(result.synthesis, null)
  assert.equal(result.decisions[0].verdicts, null)
})

test('capture-research-collapse: a researcher that returns nothing is reported, not hidden', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness((prompt, opts) => (opts.label === 'research:one:trend' ? null : researchAnswers(prompt, opts)))
  const result = await run({ request: 'the request' }, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  assert.ok(h.logs.some(line => line.includes('1 of 3 researchers returned nothing')))
  assert.equal(result.decisions[0].research.length, 2)
})
