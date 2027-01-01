export const meta = {
  name: 'research',
  description: 'Capture a request as an engineer would, research each open decision with independent researchers, collapse, check the claims, and return one route',
  whenToUse: 'A request that may have more than one way to be met, or a research question with several decisions',
  phases: [
    { title: 'Capture', detail: 'the intake specialist captures the request and names the decisions and their avenues' },
    { title: 'Research', detail: 'independent researchers for each decision, one lens each' },
    { title: 'Collapse', detail: 'agreement, disagreement and ranked options for each decision' },
    { title: 'Verify', detail: 'the claims each ranking rests on are checked against their sources' },
    { title: 'Synthesize', detail: 'one route across the decisions, then what is still missing' },
  ],
}

// Arguments: README.md, beside this file. It holds no rule of the repository:
// the capture stage runs as the intake specialist (.ai/agents/intake.md through
// its stub), and whatever binds a recommendation is passed in by the session
// that runs it, as context, rules and synthesis_brief.
const ARGUMENTS = ['request', 'context', 'date', 'decisions', 'minutes', 'spend', 'limits', 'lenses', 'researchers', 'models', 'effort',
  'max_decisions', 'max_avenues', 'verify', 'synthesize', 'rules', 'synthesis_brief', 'finished', 'note', 'capture_agent_type',
  'research_agent_type', 'intake_record']

// Text alone is the request.
const cfg = typeof args === 'string' ? { request: args } : (args || {})
const unknown = Object.keys(cfg).filter(name => !ARGUMENTS.includes(name))
if (unknown.length) throw new Error('unknown argument: ' + unknown.join(', ') + '. The arguments are ' + ARGUMENTS.join(', '))
if (!cfg.request) throw new Error('a request is required: the requester\'s own words, or a question')
const request = cfg.request
const context = cfg.context || '(none given)'
const date = cfg.date || 'not given'
const seeds = cfg.decisions || []
const maxDecisions = cfg.max_decisions || 3
const maxAvenues = cfg.max_avenues || 4
const doVerify = cfg.verify !== false
const doSynthesize = cfg.synthesize !== false
const captureAgentType = cfg.capture_agent_type === undefined ? 'intake' : cfg.capture_agent_type
const researchAgentType = cfg.research_agent_type === undefined ? 'researcher' : cfg.research_agent_type
const intakeRecord = cfg.intake_record || '.ai/agents/intake.md'
const synthesisBrief = cfg.synthesis_brief || ''
const finished = Object.assign({ capture: null, research: {}, collapse: {}, verify: {} }, cfg.finished || {})
const note = cfg.note ? cfg.note + '\n\n' : ''
const models = Object.assign(
  { capture: 'opus', collapse: 'fable', verify: 'opus', synthesis: 'fable', critic: 'opus', fallback: ['opus', 'fable'] },
  cfg.models || {})

// How hard each stage works, instead of the session's own effort. The researchers
// were 83 and 90 percent of what two runs spent on 2026-12-31, at the highest.
const effort = Object.assign(
  { capture: 'high', research: 'high', collapse: 'high', verify: 'high', synthesis: 'high', critic: 'high' },
  cfg.effort || {})

const uniq = xs => Array.from(new Set((xs || []).filter(Boolean)))
const list = xs => (xs && xs.length ? '- ' + xs.join('\n- ') : '(none)')

const everyone = cfg.researchers || [
  { model: 'fable', lens: 'fit',
    brief: 'Fit to this repository. Read the code and the owning records you cite in full (read the files; do not stop at a search match). Start from the places named below. Read the existing research records named in the context first and say what they already establish, so that nothing is researched twice. For each avenue say what exists today with file and line, what it would cost and break here, which rule or record it meets or breaks, and which measurement exists or is missing. Use the web only to confirm a fact about a dependency or a tool-chain version.' },
  { model: 'opus', lens: 'primary-sources',
    brief: 'Primary sources only: papers, official documentation, specifications, release notes, maintainers\' own statements and the projects\' own repositories. For each avenue establish what is implemented, supported, stable, experimental or abandoned as of today, and the measured results the source itself reports, each figure with its conditions. No summaries by third parties unless written by the system\'s own engineers.' },
  { model: 'opus', lens: 'trend',
    brief: 'Adoption and direction of travel, with dated figures: which production systems use each avenue and since when, who moved away and why, release cadence and maintainer activity, published migration or post-mortem accounts, and conference papers of the last twenty-four months. Say which way each avenue is moving and how strong the evidence is.' },
]
const absent = (cfg.lenses || []).filter(lens => !everyone.some(r => r.lens === lens))
if (absent.length) throw new Error('no researcher has the lens: ' + absent.join(', '))
const researchers = cfg.lenses ? everyone.filter(r => cfg.lenses.includes(r.lens)) : everyone

// ---- What the run may take ------------------------------------------------
//
// A run has a ceiling in minutes and in dollars at list price. It is shared out
// here, before anything starts, over the most the run can hold, so that it is
// known before the run and not found out after it. A stage gets its share of the
// minutes, for its agents work side by side; an agent gets its share of the
// dollars, by what its stage took and by what its model costs. Every call
// carries its agent's share, and the limiter (scripts/dev/agents/limits.py)
// holds the agent to it. The weights are what the stages took in the runs of
// 2027-01-01 (README.md, Measured).
const ceiling = { minutes: cfg.minutes || 25, spend: cfg.spend || 35 }
const WEIGHT = {
  capture: { minutes: 3, spend: 2, steps: 20 },
  research: { minutes: 7, spend: 2, steps: 20 },
  collapse: { minutes: 4, spend: 1.5, steps: 6 },
  verify: { minutes: 4, spend: 1.5, steps: 15 },
  synthesis: { minutes: 5, spend: 3, steps: 10 },
  critic: { minutes: 2, spend: 1, steps: 6 },
}
const strange = Object.keys(cfg.limits || {}).filter(stage => !WEIGHT[stage])
if (strange.length) throw new Error('no stage is called ' + strange.join(', ') + '. The stages are ' + Object.keys(WEIGHT).join(', '))
const COSTS = { fable: 2, opus: 1, sonnet: 0.5, haiku: 0.05 } // a model against opus, for the same work (.ai/limits.toml)
const costs = model => COSTS[model] || 1

// The models of every agent the run can still start. A run that completes an
// earlier one shares its ceiling among what is left.
const open = finished.capture ? finished.capture.decisions.filter(d => !d.single_path).slice(0, maxDecisions).map(d => d.id) : Array.from({ length: maxDecisions }, () => '')
const left = stage => open.filter(id => !finished[stage][id])
const agents = {
  capture: finished.capture ? [] : [models.capture],
  research: open.flatMap(id => researchers.filter(r => !(finished.research[id] || {})[r.lens]).map(r => r.model)),
  collapse: left('collapse').map(() => models.collapse),
  verify: doVerify ? left('verify').map(() => models.verify) : [],
  synthesis: doSynthesize ? [models.synthesis] : [],
  critic: doSynthesize ? [models.critic] : [],
}
const stages = Object.keys(WEIGHT).filter(stage => agents[stage].length)
const allMinutes = stages.reduce((sum, stage) => sum + WEIGHT[stage].minutes, 0)
const allSpend = stages.reduce((sum, stage) => sum + agents[stage].reduce((more, model) => more + WEIGHT[stage].spend * costs(model), 0), 0)
const share = (stage, model) => Object.assign({
  steps: WEIGHT[stage].steps,
  minutes: Math.round(10 * ceiling.minutes * WEIGHT[stage].minutes / allMinutes) / 10,
  spend: Math.round(100 * ceiling.spend * WEIGHT[stage].spend * costs(model) / allSpend) / 100,
}, (cfg.limits || {})[stage] || {})
const hold = (stage, model) => {
  const mine = share(stage, model)
  return 'You have about ' + mine.minutes + ' minutes and ' + mine.steps + ' steps. Make the calls that do not depend on each other in one step. When they are used up you are told to hand in what you have: get the strongest evidence first, and say in your result what you did not get to.'
}

// An agent that reaches its model's usage limit, or dies on an error, returns
// nothing. The stage is then run on another model, the log says so, and the
// result names it. A stage that returns nothing on every model is listed under
// `failed`: a run does not end with a missing stage unsaid. An agent skipped in
// the client looks the same from here, so it is run again too; skip it again to
// drop it.
const failed = []
const missed = label => { if (!failed.includes(label)) failed.push(label) }
const substituted = []
const ask = async (prompt, asked) => {
  const stage = asked.label.split(':')[0]
  const opts = Object.assign({ limits: share(stage, asked.model) }, asked)
  const first = await agent(note + prompt, opts)
  if (first) return first
  for (const model of models.fallback.filter(m => m !== opts.model)) {
    log(opts.label + ' returned nothing on ' + opts.model + '; running it on ' + model + '.')
    const again = await agent(
      note + 'An attempt at this task on another model returned nothing. Do the whole task below from the start.\n\n' + prompt,
      Object.assign({}, opts, { model, label: opts.label + ' (' + model + ')', limits: share(stage, model) }))
    if (again) {
      substituted.push({ stage: opts.label, asked: opts.model, ran: model })
      return again
    }
  }
  log(opts.label + ' returned nothing on any model.')
  missed(opts.label)
  return null
}

// The method's own rules; a run's rules are added from its `rules`.
const methodRules = [
  'This is research: you change nothing.',
  'A claim is verified only if you opened its source in this session. Give the URL, or the file path with its line, and the date of the source.',
  'Say what you did not check.',
  'Spend what you have on the strongest evidence for and against each avenue, and stop when more would not change your ranking.',
]
const runRules = Array.isArray(cfg.rules) ? cfg.rules : (cfg.rules ? [String(cfg.rules)] : [])
const rules = methodRules.concat(runRules).join('\n- ')

const CAPTURE = {
  type: 'object',
  properties: {
    read: { type: 'array', items: { type: 'string' }, description: 'the records read before capturing' },
    requirement: { type: 'string' },
    acceptance: { type: 'array', items: { type: 'string' }, description: 'what must be observably true when it is met' },
    constraints: { type: 'array', items: { type: 'string' } },
    terms: { type: 'array', items: { type: 'object', properties: { informal: { type: 'string' }, means: { type: 'string' } }, required: ['informal', 'means'] } },
    readings: { type: 'array', items: { type: 'string' }, description: 'points inferred, not stated' },
    for_the_owner: { type: 'array', items: { type: 'string' } },
    decisions: { type: 'array', items: { type: 'object', properties: {
      id: { type: 'string' }, title: { type: 'string' }, question: { type: 'string' },
      single_path: { type: 'boolean' },
      avenues: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, title: { type: 'string' }, summary: { type: 'string' } }, required: ['id', 'title', 'summary'] } },
      research_questions: { type: 'array', items: { type: 'string' } },
      repo_pointers: { type: 'array', items: { type: 'string' } },
    }, required: ['id', 'title', 'question', 'single_path', 'avenues', 'research_questions'] } },
  },
  required: ['requirement', 'acceptance', 'constraints', 'decisions'],
}

const FINDINGS = {
  type: 'object',
  properties: {
    lens: { type: 'string' },
    already_established: { type: 'array', items: { type: 'string' }, description: 'what existing records of the repository already settle (fit lens), or an empty list' },
    avenues: { type: 'array', items: { type: 'object', properties: {
      id: { type: 'string' },
      verdict: { type: 'string', description: 'one sentence' },
      evidence: { type: 'array', items: { type: 'object', properties: {
        claim: { type: 'string' }, source: { type: 'string', description: 'URL, or file path with line' },
        date: { type: 'string', description: 'date of the source' }, verified: { type: 'boolean' },
      }, required: ['claim', 'source', 'verified'] } },
      risks: { type: 'array', items: { type: 'string' } },
      direction: { type: 'string', description: 'rising, steady, falling or unknown, with the reason and dated figures' },
    }, required: ['id', 'verdict', 'evidence', 'risks', 'direction'] } },
    added_avenues: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, title: { type: 'string' }, summary: { type: 'string' }, why: { type: 'string' } }, required: ['id', 'title', 'summary', 'why'] } },
    ranking: { type: 'array', items: { type: 'string' }, description: 'avenue ids, best first, from this lens alone' },
    measurements: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, how: { type: 'string' }, would_change: { type: 'string' } }, required: ['what', 'how'] } },
    not_checked: { type: 'array', items: { type: 'string' } },
  },
  required: ['lens', 'avenues', 'ranking', 'not_checked'],
}

const COLLAPSE = {
  type: 'object',
  properties: {
    options: { type: 'array', items: { type: 'object', properties: {
      rank: { type: 'integer' }, id: { type: 'string' }, title: { type: 'string' }, why: { type: 'string' },
      trend: { type: 'string', description: 'where it is heading, with the dated figures that show it' },
      supported_by: { type: 'array', items: { type: 'string' } },
      first_step: { type: 'string', description: 'a concrete first step in this repository' },
      proof: { type: 'string', description: 'what a person runs and sees that proves it' },
    }, required: ['rank', 'id', 'title', 'why', 'trend', 'supported_by', 'first_step'] } },
    already_established: { type: 'array', items: { type: 'string' } },
    agreement: { type: 'array', items: { type: 'string' } },
    disagreement: { type: 'array', items: { type: 'string' } },
    unverified: { type: 'array', items: { type: 'string' } },
    key_claims: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, claim: { type: 'string' }, source: { type: 'string' } }, required: ['id', 'claim', 'source'] }, description: 'ten or fewer factual claims the ranking rests on' },
    measurements: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, how: { type: 'string' }, settles: { type: 'string' } }, required: ['what', 'how'] } },
    fold_back: { type: 'string', description: 'at most 180 words, plain language' },
  },
  required: ['options', 'agreement', 'disagreement', 'unverified', 'key_claims', 'fold_back'],
}

const VERDICTS = {
  type: 'object',
  properties: {
    verdicts: { type: 'array', items: { type: 'object', properties: {
      claim_id: { type: 'string' },
      verdict: { type: 'string', enum: ['confirmed', 'refuted', 'unverifiable'] },
      evidence: { type: 'string', description: 'the source opened and what it says' },
      corrected: { type: 'string', description: 'the corrected statement, when refuted' },
    }, required: ['claim_id', 'verdict', 'evidence'] } },
    ranking_holds: { type: 'boolean' },
    change: { type: 'string', description: 'what changes in the ranking, when it does not hold' },
    not_checked: { type: 'array', items: { type: 'string' } },
  },
  required: ['verdicts', 'ranking_holds'],
}

const SYNTHESIS = {
  type: 'object',
  properties: {
    route: { type: 'array', items: { type: 'object', properties: {
      order: { type: 'integer' }, package: { type: 'string' },
      decisions: { type: 'array', items: { type: 'string' } },
      builds: { type: 'string' }, proof: { type: 'string' },
      depends_on: { type: 'array', items: { type: 'string' } },
      rests_on_unverified: { type: 'array', items: { type: 'string' } },
    }, required: ['order', 'package', 'decisions', 'builds', 'proof'] } },
    conflicts: { type: 'array', items: { type: 'object', properties: { between: { type: 'string' }, resolution: { type: 'string' } }, required: ['between', 'resolution'] } },
    measurements: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, how: { type: 'string' }, recorded: { type: 'string' }, decides: { type: 'string' } }, required: ['what', 'how', 'decides'] }, description: 'what must be measured in this project, and what each result decides' },
    not_recommended: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, why: { type: 'string' } }, required: ['what', 'why'] } },
    for_the_owner: { type: 'array', items: { type: 'object', properties: { decision: { type: 'string' }, options: { type: 'array', items: { type: 'string' } }, recommended: { type: 'string' } }, required: ['decision', 'options'] } },
    fold_back: { type: 'string', description: 'at most 300 words, plain language' },
  },
  required: ['route', 'conflicts', 'measurements', 'not_recommended', 'for_the_owner', 'fold_back'],
}

const CRITIC = {
  type: 'object',
  properties: {
    missing: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, why: { type: 'string' }, next_step: { type: 'string' } }, required: ['what', 'why', 'next_step'] } },
    overreach: { type: 'array', items: { type: 'string' }, description: 'where the synthesis goes beyond its evidence' },
    verdict: { type: 'string' },
  },
  required: ['missing', 'overreach', 'verdict'],
}

// ---- Capture --------------------------------------------------------------

phase('Capture')
const seedText = seeds.length
  ? 'Seed decisions prepared by the session that asked. Keep each id, refine the avenues and the questions, add a decision only if the request needs one that is missing, and drop none:\n' + JSON.stringify(seeds)
  : 'No seed decisions were given.'

const captureOpts = { label: 'capture', phase: 'Capture', schema: CAPTURE, model: models.capture, effort: effort.capture }
if (captureAgentType) captureOpts.agentType = captureAgentType
const capture = finished.capture || await ask(
  (captureAgentType ? '' : 'Work as the specialist described in the file ' + intakeRecord + ': read it whole and the records it lists under "Reads first" before anything else.\n\n') +
  'Capture the request below as your specialist record says, and name in your result the records you read. ' + hold('capture', models.capture) + '\n\n' +
  'Then name the decisions the request opens, at most ' + maxDecisions + ', each with at most ' + maxAvenues + ' avenues, or one avenue with single_path true. For each decision give the question, the avenues, the questions research must answer to choose, and where in the repository a researcher should start.\n\n' +
  seedText + '\n\n' +
  'Today\'s date: ' + date + '.\n\nProject context:\n' + context + '\n\n' +
  'The request, in the requester\'s words:\n' + request,
  captureOpts)

if (!capture) throw new Error('the capture returned nothing on any model')

const seedById = {}
for (const s of seeds) seedById[s.id] = s
if (capture.decisions.length > maxDecisions) {
  log('Capture named ' + capture.decisions.length + ' decisions; the limit is ' + maxDecisions + '. Not researched: ' +
    capture.decisions.slice(maxDecisions).map(d => d.title).join('; '))
}
const decisions = capture.decisions.slice(0, maxDecisions).map(d => {
  const s = seedById[d.id] || {}
  return Object.assign({}, d, {
    research_questions: uniq([].concat(d.research_questions || [], s.research_questions || [])),
    repo_pointers: uniq([].concat(d.repo_pointers || [], s.repo_pointers || [])),
  })
})
log(decisions.length + ' decisions: ' + decisions.map(d => d.id + ' (' + d.avenues.length + ' avenues)').join(', ') +
  '. At most ' + ceiling.minutes + ' minutes and $' + ceiling.spend + ' at list price.')

// A reader needs few tools. The plain session lists every tool that is connected, half of what it starts with.
const reader = researchAgentType ? { agentType: researchAgentType } : {}

const decisionBrief = d =>
  'Requirement, as captured by intake. Work from it: it is the engineering reading of the request.\n' + capture.requirement + '\n\n' +
  'What must be observably true:\n' + list(capture.acceptance) + '\n\n' +
  'Constraints:\n' + list(capture.constraints) + '\n\n' +
  'Decision ' + d.id + ': ' + d.title + '\nQuestion: ' + d.question + '\n\n' +
  'Avenues:\n' + d.avenues.map(a => '- ' + a.id + ': ' + a.title + '. ' + a.summary).join('\n') + '\n\n' +
  'Questions research must answer:\n' + list(d.research_questions) + '\n\n' +
  'Where to start in the repository:\n' + list(d.repo_pointers) + '\n\n' +
  'Today\'s date: ' + date + '.\n\nProject context:\n' + context

// ---- Research, collapse and verify: one chain for each decision -----------

const researchStage = async d => {
  if (d.single_path || d.avenues.length < 2) {
    log(d.id + ': one sensible path; not researched.')
    return { decision: d, research: [], missing_lenses: [] }
  }
  const done = finished.research[d.id] || {}
  const answers = await parallel(researchers.map(r => () =>
    done[r.lens] ? Promise.resolve(Object.assign({ lens: r.lens }, done[r.lens])) : ask(
      'You are one of ' + researchers.length + ' independent researchers on one decision; you do not see the others\' work. Your lens: ' + r.lens + '. ' + r.brief + '\n\n' + hold('research', r.model) + '\n\n' +
      'Rules of this run:\n- ' + rules + '\n\n' +
      'Research every avenue of the decision below from your lens only. If you find an avenue the list misses, add it under added_avenues and treat it like the others. For each avenue give a one-sentence verdict, the evidence (each claim with its source and the source\'s date), the risks, and its direction of travel. Rank the avenues from your lens alone. Name the measurements that would settle the decision in this project: what to measure, with what, and which result would change the ranking.\n\n' +
      decisionBrief(d),
      Object.assign({ label: 'research:' + d.id + ':' + r.lens, phase: 'Research', schema: FINDINGS, model: r.model, effort: r.effort || effort.research }, reader))
  ))
  const missing = researchers.filter((r, i) => !answers[i]).map(r => r.lens)
  missing.forEach(lens => missed('research:' + d.id + ':' + lens))
  const kept = researchers.filter((r, i) => answers[i] && answers[i].file).map(r => r.lens)
  for (const stage of ['collapse', 'verify']) if (finished[stage][d.id]) kept.push(stage)
  if (kept.length) log(d.id + ': finished earlier, not run again: ' + kept.join(', ') + '.')
  if (missing.length) log(d.id + ': ' + missing.length + ' of ' + researchers.length + ' researchers returned nothing (' + missing.join(', ') + ').')
  // A lens goes by the name this run gave it, not by what its researcher called itself.
  const research = researchers.map((r, i) => answers[i] && Object.assign({}, answers[i], { lens: r.lens })).filter(Boolean)
  return { decision: d, research, missing_lenses: missing }
}

const collapseStage = async prev => {
  if (!prev.research.length) return Object.assign({}, prev, { collapse: null })
  const d = prev.decision
  const collapse = finished.collapse[d.id] || await ask(
    prev.research.length + ' independent researchers examined one decision, each from one lens; none saw the others. Collapse their findings into one result for the session that asked.\n\n' +
    'Work from the findings below and do not research again: an independent verifier opens the sources after you. Open a file of this repository only to place a first step. ' + hold('collapse', models.collapse) + '\n\n' +
    (prev.missing_lenses.length ? 'The ' + prev.missing_lenses.join(' and ') + ' lens returned nothing. Say under unverified what this result therefore cannot settle.\n\n' : '') +
    '- Already established: what the repository\'s existing records settle, as the fit lens reported.\n' +
    '- Agreement: what every lens found.\n' +
    '- Disagreement: where they differ, and which evidence is stronger and why. A source opened and dated beats a recollection; a measurement beats an opinion; this repository\'s own code and records beat a general claim when the question is fit.\n' +
    '- Rank the avenues, including any a researcher added. Number 1 is the one the verified evidence and the direction of travel favour; state its trend with the dated figures that show it. Do not rank on unverified claims; list those under unverified.\n' +
    '- Give each option a concrete first step in this repository and the proof a person can run and see.\n' +
    '- Key claims: the ten or fewer factual claims the ranking rests on, each with the source the researcher gave, so that they can be checked independently.\n' +
    '- Measurements: what must be measured in this project to settle what the sources cannot.\n' +
    '- Fold-back: at most 180 words, plain language; gloss any term of art.\n\n' +
    decisionBrief(d) + '\n\nFindings, one for each lens:\n' + prev.research.map(r => r.file
      ? 'Lens ' + r.lens + ': the JSON file ' + r.file + '. Read it whole, in parts if one read does not hold it.'
      : 'Lens ' + r.lens + ': ' + JSON.stringify(r)).join('\n'),
    Object.assign({ label: 'collapse:' + d.id, phase: 'Collapse', schema: COLLAPSE, model: models.collapse, effort: effort.collapse }, reader))
  return Object.assign({}, prev, { collapse })
}

const verifyStage = async prev => {
  if (!doVerify || !prev.collapse || !(prev.collapse.key_claims || []).length) return Object.assign({}, prev, { verdicts: null })
  const d = prev.decision
  const verdicts = finished.verify[d.id] || await ask(
    'You are an independent verifier, and your job is to find what is wrong. Below are the claims a ranking rests on, each with the source a researcher gave. For each claim open the source yourself, or a better primary source, and try to refute it: a wrong figure, a wrong date, the wrong system, an overstatement, something out of date as of ' + date + ', or something the source does not say. Mark it confirmed only if you read it in a source you opened in this session; refuted with the corrected statement and its source; unverifiable when no source could be opened, saying what you tried. A claim about this repository is checked by reading the file it names. Then judge: with the refuted and unverifiable claims removed, does the ranking still hold, and if not, what changes?\n\n' +
    hold('verify', models.verify) + '\n\nRules of this run:\n- ' + rules + '\n\n' +
    'Decision ' + d.id + ': ' + d.title + '\nQuestion: ' + d.question + '\n\n' +
    'Ranking:\n' + prev.collapse.options.map(o => o.rank + '. ' + o.id + ' ' + o.title + ': ' + o.why).join('\n') + '\n\n' +
    'Claims:\n' + JSON.stringify(prev.collapse.key_claims) + '\n\nToday\'s date: ' + date + '.',
    Object.assign({ label: 'verify:' + d.id, phase: 'Verify', schema: VERDICTS, model: models.verify, effort: effort.verify }, reader))
  return Object.assign({}, prev, { verdicts })
}

const ended = await pipeline(decisions, researchStage, collapseStage, verifyStage)
decisions.forEach((d, i) => { if (!ended[i]) missed('decision:' + d.id) })
const chains = ended.filter(Boolean)

// What is missing is said in the log and carried in the result.
const finish = (synthesis, critic) => {
  if (failed.length) log('Incomplete: ' + failed.join(', ') + ' returned nothing. Complete it with scripts/dev/agents/workflows.py.')
  return { date, ceiling, capture, decisions: chains, synthesis, critic, substituted, failed }
}

const researched = chains.filter(c => c.collapse)
if (!researched.length) log('No decision was collapsed, so there is no route.')
if (!doSynthesize || !researched.length) return finish(null, null)

// ---- Synthesize: one route, then what is missing ---------------------------

phase('Synthesize')
const forSynthesis = researched.map(c => ({
  decision: { id: c.decision.id, title: c.decision.title, question: c.decision.question },
  options: c.collapse.options,
  already_established: c.collapse.already_established || [],
  agreement: c.collapse.agreement,
  disagreement: c.collapse.disagreement,
  unverified: c.collapse.unverified,
  measurements: c.collapse.measurements || [],
  key_claims: c.collapse.key_claims,
  verdicts: c.verdicts ? c.verdicts.verdicts : 'not verified',
  ranking_holds: c.verdicts ? c.verdicts.ranking_holds : 'not verified',
  change: c.verdicts ? (c.verdicts.change || '') : '',
}))

const synthesis = await ask(
  'You are writing the result of a research run for the session that asked. ' + researched.length + ' decisions were researched independently (several lenses each), collapsed, and their key claims checked by an independent verifier. Build one route from them.\n\n' +
  'Use what was confirmed. Where a point rests on a claim that stayed unverified, say so on that package. Where the verifier refuted a claim or said a ranking does not hold, follow the verifier. ' + hold('synthesis', models.synthesis) + '\n\n' +
  '- route: ordered packages. Each names the decisions it draws on, what is built, the proof a person can run and see, and what it depends on. Order by dependency and by how early a package yields something measurable.\n' +
  '- conflicts: where the first choice of one decision constrains or contradicts another\'s, and the resolution.\n' +
  '- measurements: what must be measured in this project, how, where the result is recorded, and what each result decides.\n' +
  '- not_recommended: what to leave alone, with the reason and the evidence.\n' +
  '- for_the_owner: only decisions that no record, research or measurement can settle, each with its options and what each costs.\n' +
  '- fold_back: at most 300 words, plain language; gloss any term of art.\n\n' +
  (synthesisBrief ? 'This run\'s route must also state:\n' + synthesisBrief + '\n\n' : '') +
  'Requirement:\n' + capture.requirement + '\n\nWhat must be observably true:\n' + list(capture.acceptance) + '\n\nConstraints:\n' + list(capture.constraints) + '\n\n' +
  'Today\'s date: ' + date + '.\n\nProject context:\n' + context + '\n\nDecisions:\n' + JSON.stringify(forSynthesis),
  Object.assign({ label: 'synthesis', phase: 'Synthesize', schema: SYNTHESIS, model: models.synthesis, effort: effort.synthesis }, reader))

const critic = synthesis ? await ask(
  'You are the completeness critic of a research run. You took no part in it. From the captured requirement, the decisions, what each researcher said it did not check, the verifier\'s verdicts and the synthesis, say what is missing: (1) anything the requirement asks that no decision researched; (2) a lens that returned nothing or little; (3) claims the route rests on that stayed unverified or were refuted; (4) sources that should have been read and were not; (5) where the synthesis goes beyond its evidence. For each say why it matters and the smallest next step that closes it. Be specific. Do not praise. ' + hold('critic', models.critic) + '\n\n' +
  'Requirement:\n' + capture.requirement + '\n\nWhat must be observably true:\n' + list(capture.acceptance) + '\n\n' +
  'Readings made at intake:\n' + list(capture.readings) + '\n\n' +
  'Decisions, with what each lens did not check and the verdicts:\n' + JSON.stringify(chains.map(c => ({
    decision: c.decision.id + ' ' + c.decision.title,
    missing_lenses: c.missing_lenses,
    lenses: c.research.map(r => ({
      lens: r.lens,
      avenues: r.file ? r.avenues : r.avenues.length,
      evidence: r.file ? r.evidence : r.avenues.reduce((n, a) => n + a.evidence.length, 0),
      not_checked: r.not_checked,
    })),
    unverified: c.collapse ? c.collapse.unverified : [],
    verdicts: c.verdicts ? c.verdicts.verdicts.map(v => v.claim_id + ': ' + v.verdict) : 'not verified',
    ranking_holds: c.verdicts ? c.verdicts.ranking_holds : 'not verified',
  }))) + '\n\nSynthesis:\n' + JSON.stringify(synthesis),
  Object.assign({ label: 'critic', phase: 'Synthesize', schema: CRITIC, model: models.critic, effort: effort.critic }, reader)) : null

return finish(synthesis, critic)
