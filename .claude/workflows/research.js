export const meta = {
  "name": "research",
  "description": "Research a request in full: capture it as an engineer would, research at most three open decisions with three independent researchers each (this repository, primary sources, adoption and trend), collapse into ranked options, check the claims, and return one route. Held to 25 minutes and 35 dollars at list price; minutes, spend and max_decisions change that",
  "whenToUse": "A request with several open decisions, before plans or decision records are written"
}

// Made by `python scripts/ci/client_stubs.py` from
// .ai/workflows/research/variants/research.json. Not edited by hand.
return await workflow({ scriptPath: '.ai/workflows/research/workflow.js' },
  Object.assign({"minutes": 25, "spend": 35, "max_decisions": 3}, typeof args === 'string' ? { request: args } : args))
