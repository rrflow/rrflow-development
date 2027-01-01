export const meta = {
  "name": "research-quick",
  "description": "Research one decision: this repository and primary sources, ranked options, claims checked, no route. Held to 15 minutes and 8 dollars at list price; minutes and spend change that",
  "whenToUse": "One question with more than one way to answer it, when a full run is not needed"
}

// Made by `python scripts/ci/client_stubs.py` from
// .ai/workflows/research/variants/research-quick.json. Not edited by hand.
return await workflow({ scriptPath: '.ai/workflows/research/workflow.js' },
  Object.assign({"minutes": 15, "spend": 8, "max_decisions": 1, "max_avenues": 3, "lenses": ["fit", "primary-sources"], "synthesize": false}, typeof args === 'string' ? { request: args } : args))
