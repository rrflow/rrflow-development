export const meta = {
  "name": "research",
  "description": "Research a request in full: capture it as an engineer would, research every open decision with three independent researchers (this repository, primary sources, adoption and trend), collapse into ranked options, check the claims, and return one route",
  "whenToUse": "A request with several open decisions, before plans or decision records are written"
}

// Made by `python scripts/ci/client_stubs.py` from
// .ai/workflows/research/variants/research.json. Not edited by hand.
return await workflow({ scriptPath: '.ai/workflows/research/workflow.js' },
  Object.assign({}, typeof args === 'string' ? { request: args } : args))
