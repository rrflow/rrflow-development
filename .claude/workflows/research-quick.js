export const meta = {
  "name": "research-quick",
  "description": "Research one or two decisions: this repository and primary sources, ranked options, claims checked, no route",
  "whenToUse": "One question with more than one way to answer it, when a full run is not needed"
}

// Made by `python scripts/ci/client_stubs.py` from
// .ai/workflows/research/variants/research-quick.json. Not edited by hand.
return await workflow({ scriptPath: '.ai/workflows/research/workflow.js' },
  Object.assign({"max_decisions": 2, "max_avenues": 3, "lenses": ["fit", "primary-sources"], "synthesize": false}, typeof args === 'string' ? { request: args } : args))
