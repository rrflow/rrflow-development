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

test('no workflow script reads the clock or a random source', () => {
  // A run must be resumable from its journal, so a script may not depend on either.
  for (const name of scripts) {
    const { text } = load(name)
    assert.doesNotMatch(text, /Date\.now\(|Math\.random\(|new Date\(\)/, name)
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
  const label = opts.label.replace(/ \([a-z]+\)$/, '') // a second attempt carries its model in the label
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

/** Answers as `researchAnswers` does, except for the stages whose label `refused` matches. */
const refusing = refused => (prompt, opts) => (refused.test(opts.label) ? null : researchAnswers(prompt, opts))

test('capture-research-collapse: a stage whose model returns nothing runs on another, and the result says so', async () => {
  const { run } = load('capture-research-collapse.js')
  // One model's usage limit is reached after the research: the collapse, synthesis and critic are refused.
  const h = harness((prompt, opts) => (opts.model === 'fable' && !/^(capture|research)/.test(opts.label) ? null : researchAnswers(prompt, opts)))
  const result = await run({ request: RAW }, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  assert.deepEqual(result.substituted, [
    { stage: 'collapse:one', asked: 'fable', ran: 'opus' },
    { stage: 'synthesis', asked: 'fable', ran: 'opus' },
    { stage: 'critic', asked: 'fable', ran: 'opus' },
  ])
  assert.deepEqual(result.failed, [])
  assert.equal(result.synthesis.fold_back, 'short')
  assert.ok(h.logs.includes('collapse:one returned nothing on fable; running it on opus.'))
  const again = h.calls.find(c => c.opts.label === 'collapse:one (opus)')
  assert.equal(again.opts.model, 'opus')
  assert.ok(again.opts.schema, 'the second attempt is held to the same schema')
  assert.ok(again.prompt.endsWith(h.calls.find(c => c.opts.label === 'collapse:one').prompt), 'and is given the same task')
})

test('capture-research-collapse: a run that could not collapse anything says so', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness(refusing(/^collapse:/))
  const result = await run({ request: RAW }, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  assert.equal(result.synthesis, null)
  assert.deepEqual(result.failed, ['collapse:one'])
  assert.equal(result.decisions[0].research.length, 3, 'the finished research is still returned')
  assert.ok(h.logs.includes('No decision was collapsed, so there is no route.'))
  assert.ok(h.logs.some(line => line.startsWith('Incomplete: collapse:one returned nothing.')))
})

test('capture-research-collapse: a missing lens is named to the collapse and in the result', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness(refusing(/^research:one:fit/))
  const result = await run({ request: RAW }, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  assert.deepEqual(h.calls.filter(c => c.opts.label.startsWith('research:one:fit')).map(c => c.opts.model), ['fable', 'opus'])
  assert.deepEqual(result.decisions[0].missing_lenses, ['fit'])
  assert.equal(result.decisions[0].research.length, 2)
  assert.deepEqual(result.failed, ['research:one:fit'])
  assert.match(h.calls.find(c => c.opts.label === 'collapse:one').prompt, /The fit lens returned nothing\. Say under unverified/)
  assert.ok(h.logs.some(line => line.includes('1 of 3 researchers returned nothing (fit)')))
})

test('capture-research-collapse: the fallback can be turned off', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness(refusing(/^verify:/))
  const result = await run({ request: RAW, models: { fallback: [] } }, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  assert.equal(h.calls.filter(c => c.opts.label.startsWith('verify:')).length, 1)
  assert.deepEqual(result.failed, ['verify:one'])
  assert.deepEqual(result.substituted, [])
})

test('capture-research-collapse: what an earlier run finished is not run again', async () => {
  const { run } = load('capture-research-collapse.js')
  const h = harness(researchAnswers)
  const kept = lens => ({ file: `C:/kept/one.${lens}.json`, avenues: 4, evidence: 30, not_checked: ['a source behind a login'] })
  const result = await run({
    request: RAW, note: 'Completing an earlier run.',
    finished: { capture: captureAnswer, research: { one: { fit: kept('fit'), trend: kept('trend') } } },
  }, h.agent, h.parallel, h.pipeline, h.phase, h.log, { total: null }, null)
  assert.deepEqual(h.calls.map(c => c.opts.label), ['research:one:primary-sources', 'collapse:one', 'verify:one', 'synthesis', 'critic'])
  assert.ok(h.logs.includes('one: finished earlier, not run again: fit, trend.'))
  // The collapse gets the finished lenses by file and the new one in full.
  const collapse = h.calls.find(c => c.opts.label === 'collapse:one').prompt
  assert.match(collapse, /Lens fit: the JSON file C:\/kept\/one\.fit\.json\. Read it whole/)
  assert.match(collapse, /Lens primary-sources: \{"lens"/)
  // The critic is told how much each lens found, finished earlier or not.
  assert.match(h.calls.find(c => c.opts.label === 'critic').prompt, /"lens":"fit","avenues":4,"evidence":30,"not_checked":\["a source behind a login"\]/)
  for (const call of h.calls) assert.ok(call.prompt.startsWith('Completing an earlier run.\n\n'), call.opts.label)
  assert.deepEqual(result.failed, [])
})

test('capture-research-collapse: only one place starts an agent', () => {
  const { text } = load('capture-research-collapse.js')
  assert.equal(text.match(/\bagent\(/g).length, 2, 'the first attempt and the second, both in ask()')
})
