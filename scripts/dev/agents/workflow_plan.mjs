// What a workflow would start, without starting it.
//
//     node scripts/dev/agents/workflow_plan.mjs < {"script": "<text>", "args": {...}, "root": "<repository>"}
//
// A workflow script is deterministic given what its agents return, and it can reach nothing but the functions its client
// hands it. So it is run here with stand-ins: an agent that returns the smallest answer its schema allows, with six
// entries in every list, and nothing else. What it asks for is its plan; lists make that an upper bound for a script that
// starts an agent for each entry. A script that never stops asking is cut off.
import { readFileSync } from 'node:fs'
import { isAbsolute, join } from 'node:path'
import vm from 'node:vm'

const ENTRIES = 6
const MOST = 400
const { script, args, root } = JSON.parse(readFileSync(0, 'utf8'))

function answer(schema, depth = 0) {
  if (!schema || depth > 8) return 'text'
  if (schema.enum) return schema.enum[0]
  const type = Array.isArray(schema.type) ? schema.type[0] : schema.type
  if (type === 'object' || schema.properties) {
    return Object.fromEntries(Object.entries(schema.properties || {}).map(([name, one]) => [name, answer(one, depth + 1)]))
  }
  if (type === 'array') {
    return Array.from({ length: ENTRIES }, (_, at) => {
      const one = answer(schema.items, depth + 1)
      return one && typeof one === 'object' && typeof one.id === 'string' ? { ...one, id: `entry-${at}` } : one
    })
  }
  return type === 'number' || type === 'integer' ? 1 : type === 'boolean' ? false : 'text'
}

const agents = []
class Enough extends Error {}
const agent = async (prompt, options = {}) => {
  if (agents.length >= MOST) throw new Enough(`more than ${MOST} agents`)
  agents.push({ label: String(options.label || ''), phase: String(options.phase || ''), model: String(options.model || ''), effort: String(options.effort || ''), limits: options.limits || null })
  return options.schema ? answer(options.schema) : 'text'
}
const parallel = tasks => Promise.all(tasks.map(async task => { try { return await task() } catch (error) { if (error instanceof Enough) throw error; return null } }))
const pipeline = (items, ...stages) => Promise.all(items.map(async (item, at) => {
  let value = item
  try { for (const stage of stages) value = await stage(value, item, at); return value } catch (error) { if (error instanceof Enough) throw error; return null }
}))

function run(text, given, nested = false) {
  const workflow = async (named, passed) => {
    if (nested) throw new Error('a workflow inside a workflow cannot start another')
    const path = typeof named === 'string' ? join('.claude', 'workflows', `${named}.js`) : named.scriptPath
    return run(readFileSync(isAbsolute(path) ? path : join(root, path), 'utf8'), passed, true)
  }
  const world = vm.createContext({ args: given, agent, parallel, pipeline, workflow, phase() {}, log() {}, console: { log() {} }, budget: { total: null, spent: () => 0, remaining: () => Infinity } })
  return vm.runInContext(`(async () => {${text.replace(/^\s*export const meta/, 'const meta')}\n})()`, world, { timeout: 5000 })
}

let stopped = null
try {
  await Promise.race([run(script, args), new Promise((_, reject) => setTimeout(() => reject(new Error('it did not end in five seconds')), 5000).unref())])
} catch (error) {
  stopped = String(error && error.message || error).split('\n')[0]
}
process.stdout.write(JSON.stringify({ agents, stopped }))
process.exit(0)
