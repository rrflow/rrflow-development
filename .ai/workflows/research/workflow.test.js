// Tests for the research workflow: node --test .ai/workflows/research/workflow.test.js
//
// A workflow script runs inside an AI client, which supplies `args`, `agent`,
// `parallel`, `pipeline`, `phase`, `log`, `budget` and `workflow`. These tests
// run it with stand-ins for those, so that its control flow is exercised
// without starting a session.
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const text = readFileSync(join(here, 'workflow.js'), 'utf8')
const variants = readdirSync(join(here, 'variants')).map(file => [file, JSON.parse(readFileSync(join(here, 'variants', file), 'utf8'))])

/** The script's text as the body of an async function. */
const script = new Function('args', 'agent', 'parallel', 'pipeline', 'phase', 'log', 'budget', 'workflow',
  `return (async () => {${text.replace('export const meta', 'const meta')}\n})()`)

/** The meta block alone, evaluated with nothing in scope: it must be a literal. */
const meta = new Function(`"use strict"; return (${text.slice('export const meta = '.length, text.indexOf('\n}\n') + 2)})`)()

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
  const phase = title => phases.push(title)
  const log = line => logs.push(line)
  return { calls, logs, phases, run: args => script(args, agent, parallel, pipeline, phase, log, { total: null }, null) }
}

test('it is named for its folder, and its meta block is a literal', () => {
  assert.match(text, /^export const meta = \{/, 'a script begins with its meta block')
  assert.equal(meta.name, basename(here))
  for (const entry of meta.phases) assert.equal(typeof entry.title, 'string')
})

test('it reads neither the clock nor a random source', () => {
  // A run must be resumable from its journal, so a script may not depend on either.
  assert.doesNotMatch(text, /Date\.now\(|Math\.random\(|new Date\(\)/)
})

test('the README names exactly the arguments it takes', () => {
  const taken = new Function(`return ${text.match(/const ARGUMENTS = (\[[^\]]+\])/)[1]}`)()
  const table = readFileSync(join(here, 'README.md'), 'utf8').split('## Arguments')[1].split('\n## ')[0]
  assert.deepEqual([...table.matchAll(/^\| `([a-z_]+)` \|/gm)].map(m => m[1]).sort(), [...taken].sort())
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

test('a request is required', async () => {
  const h = harness(researchAnswers)
  await assert.rejects(h.run({}), /a request is required/)
  assert.equal(h.calls.length, 0)
})

test('capture, three lenses, collapse, verify, synthesis and critic', async () => {
  const h = harness(researchAnswers)
  const result = await h.run(
    { request: RAW, date: '2026-12-31', rules: ['run no build', 'open nothing under target'],
      synthesis_brief: 'state the defaults',
      decisions: [{ id: 'one', repo_pointers: ['src/place.rs'], research_questions: ['from seed'] }] })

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
    assert.match(call.prompt, /You have about \d+(\.\d)? minutes and \d+ steps\./)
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

test('rules as one string, a plain capture session, and no verification', async () => {
  const h = harness(researchAnswers)
  const result = await h.run(
    { request: 'the request', rules: 'one rule', capture_agent_type: '', verify: false, synthesize: false })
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

test('the ceiling of a run is shared out before anything starts, by stage and by model', async () => {
  const h = harness(researchAnswers)
  const result = await h.run({ request: RAW, minutes: 25, spend: 35, max_decisions: 1 })
  assert.deepEqual(result.ceiling, { minutes: 25, spend: 35 })
  const held = Object.fromEntries(h.calls.map(c => [c.opts.label, c.opts.limits]))
  const spent = Object.values(held).reduce((sum, one) => sum + one.spend, 0)
  assert.ok(Math.abs(spent - 35) < 0.05, `the agents together may spend the ceiling, not ${spent}`)
  const near = (one, other, why) => assert.ok(Math.abs(one - other) < 0.05, `${why}: ${one}, ${other}`)
  near(held['research:one:fit'].spend, 2 * held['research:one:trend'].spend, 'the larger model costs twice as much for the same work')
  const minutes = [held.capture, held['research:one:fit'], held['collapse:one'], held['verify:one'], held.synthesis, held.critic]
  near(minutes.reduce((sum, one) => sum + one.minutes, 0), 25, 'the stages follow one another')
  for (const call of h.calls) assert.ok(call.prompt.includes(`You have about ${call.opts.limits.minutes} minutes and ${call.opts.limits.steps} steps.`), call.opts.label)
})

test('a stage can be given its own limits, and a second attempt gets what its model costs', async () => {
  const h = harness((prompt, opts) => (opts.model === 'fable' ? null : researchAnswers(prompt, opts)))
  await h.run({ request: RAW, limits: { research: { steps: 9 }, critic: { spend: 0.1 } } })
  const held = Object.fromEntries(h.calls.map(c => [c.opts.label, c.opts.limits]))
  assert.equal(held['research:one:trend'].steps, 9)
  assert.equal(held.critic.spend, 0.1)
  assert.ok(Math.abs(held['collapse:one'].spend - 2 * held['collapse:one (opus)'].spend) < 0.02)
  await assert.rejects(h.run({ request: RAW, limits: { reserch: { steps: 9 } } }), /no stage is called reserch\. The stages are capture, research,/)
})

test('everything but the capture runs as a reader with few tools', async () => {
  const types = async args => {
    const h = harness(researchAnswers)
    await h.run({ request: RAW, ...args })
    return [...new Set(h.calls.filter(c => c.opts.label !== 'capture').map(c => c.opts.agentType))]
  }
  assert.deepEqual(await types({}), ['researcher'])
  assert.deepEqual(await types({ research_agent_type: '' }), [undefined])
})

test('a stage whose model returns nothing runs on another, and the result says so', async () => {
  // One model's usage limit is reached after the research: the collapse, synthesis and critic are refused.
  const h = harness((prompt, opts) => (opts.model === 'fable' && !/^(capture|research)/.test(opts.label) ? null : researchAnswers(prompt, opts)))
  const result = await h.run({ request: RAW })
  assert.deepEqual(result.substituted, [
    { stage: 'collapse:one', asked: 'fable', ran: 'opus' },
    { stage: 'synthesis', asked: 'fable', ran: 'opus' },
  ])
  assert.deepEqual(result.failed, [])
  assert.equal(result.synthesis.fold_back, 'short')
  assert.ok(h.logs.includes('collapse:one returned nothing on fable; running it on opus.'))
  const again = h.calls.find(c => c.opts.label === 'collapse:one (opus)')
  assert.equal(again.opts.model, 'opus')
  assert.ok(again.opts.schema, 'the second attempt is held to the same schema')
  assert.ok(again.prompt.endsWith(h.calls.find(c => c.opts.label === 'collapse:one').prompt), 'and is given the same task')
})

test('a run that could not collapse anything says so', async () => {
  const h = harness(refusing(/^collapse:/))
  const result = await h.run({ request: RAW })
  assert.equal(result.synthesis, null)
  assert.deepEqual(result.failed, ['collapse:one'])
  assert.equal(result.decisions[0].research.length, 3, 'the finished research is still returned')
  assert.ok(h.logs.includes('No decision was collapsed, so there is no route.'))
  assert.ok(h.logs.some(line => line.startsWith('Incomplete: collapse:one returned nothing.')))
})

test('a missing lens is named to the collapse and in the result', async () => {
  const h = harness(refusing(/^research:one:fit/))
  const result = await h.run({ request: RAW })
  assert.deepEqual(h.calls.filter(c => c.opts.label.startsWith('research:one:fit')).map(c => c.opts.model), ['fable', 'opus'])
  assert.deepEqual(result.decisions[0].missing_lenses, ['fit'])
  assert.equal(result.decisions[0].research.length, 2)
  assert.deepEqual(result.failed, ['research:one:fit'])
  assert.match(h.calls.find(c => c.opts.label === 'collapse:one').prompt, /The fit lens returned nothing\. Say under unverified/)
  assert.ok(h.logs.some(line => line.includes('1 of 3 researchers returned nothing (fit)')))
})

test('the fallback can be turned off', async () => {
  const h = harness(refusing(/^verify:/))
  const result = await h.run({ request: RAW, models: { fallback: [] } })
  assert.equal(h.calls.filter(c => c.opts.label.startsWith('verify:')).length, 1)
  assert.deepEqual(result.failed, ['verify:one'])
  assert.deepEqual(result.substituted, [])
})

test('what an earlier run finished is not run again', async () => {
  const h = harness(researchAnswers)
  const kept = lens => ({ file: `C:/kept/one.${lens}.json`, avenues: 4, evidence: 30, not_checked: ['a source behind a login'] })
  const result = await h.run({
    request: RAW, note: 'Completing an earlier run.',
    finished: { capture: captureAnswer, research: { one: { fit: kept('fit'), trend: kept('trend') } } },
  })
  assert.deepEqual(h.calls.map(c => c.opts.label), ['research:one:primary-sources', 'collapse:one', 'verify:one', 'synthesis', 'critic'])
  assert.ok(h.logs.includes('one: finished earlier, not run again: fit, trend.'))
  // The collapse gets the finished lenses by file and the new one in full.
  const collapse = h.calls.find(c => c.opts.label === 'collapse:one').prompt
  assert.match(collapse, /Lens fit: the JSON file C:\/kept\/one\.fit\.json\. Read it whole/)
  assert.match(collapse, /Lens primary-sources: \{"lens"/)
  // What is left shares the whole ceiling.
  assert.ok(Math.abs(h.calls.reduce((sum, c) => sum + c.opts.limits.spend, 0) - 35) < 0.05)
  // The critic is told how much each lens found, finished earlier or not.
  assert.match(h.calls.find(c => c.opts.label === 'critic').prompt, /"lens":"fit","avenues":4,"evidence":30,"not_checked":\["a source behind a login"\]/)
  for (const call of h.calls) assert.ok(call.prompt.startsWith('Completing an earlier run.\n\n'), call.opts.label)
  assert.deepEqual(result.failed, [])
})

test('each stage has its own effort, and an argument changes one', async () => {
  const efforts = async args => {
    const h = harness(researchAnswers)
    await h.run({ request: RAW, ...args })
    return Object.fromEntries(h.calls.map(c => [c.opts.label.split(':')[0], c.opts.effort]))
  }
  assert.deepEqual(await efforts({}), { capture: 'high', research: 'high', collapse: 'high', verify: 'high', synthesis: 'high', critic: 'high' })
  assert.equal((await efforts({ effort: { research: 'medium' } })).research, 'medium')
})

test('text alone is the request', async () => {
  const h = harness(researchAnswers)
  await h.run(RAW)
  assert.ok(h.calls[0].prompt.endsWith(RAW))
})

test('an unknown argument or lens is refused before anything starts', async () => {
  const h = harness(researchAnswers)
  await assert.rejects(h.run({ request: RAW, max_decision: 1 }), /unknown argument: max_decision\. The arguments are request,/)
  await assert.rejects(h.run({ request: RAW, lenses: ['fit', 'rumour'] }), /no researcher has the lens: rumour/)
  assert.equal(h.calls.length, 0)
})

test('a finished collapse and check are not run again', async () => {
  const h = harness(researchAnswers)
  const done = lens => ({ file: `C:/kept/one.${lens}.json`, avenues: 2, evidence: 9, not_checked: [] })
  const result = await h.run({ request: RAW, finished: { capture: captureAnswer,
    research: { one: { fit: done('fit'), 'primary-sources': done('primary-sources'), trend: done('trend') } },
    collapse: { one: researchAnswers('', { label: 'collapse:one' }) }, verify: { one: researchAnswers('', { label: 'verify:one' }) } } })
  assert.deepEqual(h.calls.map(c => c.opts.label), ['synthesis', 'critic'])
  assert.ok(h.logs.includes('one: finished earlier, not run again: fit, primary-sources, trend, collapse, verify.'))
  assert.equal(result.synthesis.fold_back, 'short')
})

test('every variant runs, with the lenses and stages it names', async () => {
  const expected = {
    'research.json': ['capture', 'research:one:fit', 'research:one:primary-sources', 'research:one:trend', 'collapse:one', 'verify:one', 'synthesis', 'critic'],
    'research-quick.json': ['capture', 'research:one:fit', 'research:one:primary-sources', 'collapse:one', 'verify:one'],
  }
  assert.deepEqual(variants.map(([file]) => file).sort(), Object.keys(expected).sort())
  for (const [file, variant] of variants) {
    assert.equal(typeof variant.description, 'string', file)
    const h = harness(researchAnswers)
    await h.run({ ...variant.arguments, request: RAW })
    assert.deepEqual(h.calls.map(c => c.opts.label), expected[file], file)
  }
})

test('only one place starts an agent', () => {
  assert.equal(text.match(/\bagent\(/g).length, 2, 'the first attempt and the second, both in ask()')
})
