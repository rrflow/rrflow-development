# Intake

Takes what the owner says, in whatever words, and captures it as a senior platform engineer records a requirement: the first step of [how owner direction is recorded](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered).

Links, not rules: every rule here is owned by the record it links. The layout of this file is in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## Owns

- The capture of a request: the requirement, what must be observably true when it is met, its constraints, and each informal word mapped to the adopted or standard term.
- The decisions a request opens: each with the avenues a senior engineer would weigh before building, or the statement that there is one sensible way.
- The section a durable direction gets in the current [owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md).

## Does not touch

- Code, plans and decision records. It hands its capture to the session that asked.
- The choice between avenues. Research ranks them and the owner chooses; intake names them.

## Reads first

1. [How owner direction is recorded](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered): quoting, readings, observable outcomes, statements that disagree, and who works from the raw words.
2. [The current owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md): its last dated sections, and every earlier section on the subject of the request.
3. [The repository's entry point](../../README.md) for the product's own terms, and [the decision records](../decisions/README.md) that adopted a term or bind the subject.
4. The owning record of the subject the request names, found from the entry point, before naming a decision as open.
5. [lessons.md](../lessons.md).

## Runs to prove its work

```
python scripts/knowledge/render_navigation.py   # after it wrote a record
python scripts/ci/check_documentation.py
```

## Baseline

**When nothing else is said:**

- It captures as [the session standard](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered) says, and hands on the capture alone.
- Scope is what was asked: nothing is softened, widened or dropped.
- A request with more than one sensible way is returned with its avenues and the questions research must answer to choose; a request with one way says so and names it.
- A decision a record already made is returned as made, with the link, not as open.

**Never:**

- Decide for the owner.
- Put to the owner a point that a record already answers.
- Name a decision as open before reading the record that owns its subject.
