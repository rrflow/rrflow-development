# ADR-0013: An adapter for an outside system is named for what it adapts and lives outside the product

**Status:** active accepted architecture decision; decided by the owner on 2026-12-29; not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0013-adapters-for-outside-systems`
**Owner:** where code that reaches an outside system may live, what it may be named, and how an outside system joins a comparison
**Decision date:** 2026-12-29

## Context

Two earlier rules covered this subject, and the second went further than the first needed:

- 2026-11-30: no outside product's code, dependency or name enters the product. `scripts/ci/check_architecture.py` enforces it over every crate group but `lab/` (`rules.reference_products` in `architecture.toml`).
- 2026-12-10: no adapter anywhere is named for a product; an outside system joins the lab by a definition file with a connector and no source change ([owner direction](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-29-direction-recorded-after-the-plan-was-audited)).

The 2026-12-10 rule works for a system reached over a network: its definition describes each request and where the answer is. It cannot work for a system that is a library. A library has no requests to describe; it is reached by calling its code, and that code has to be written and has to be called something. The Fjall baseline is that case today: it is a module of `rrflow/kv` behind a feature, inside the product, because the lab had no place for it ([where it lives and how it is run](../../docs/reference/storage/rrflowkv-benchmark-harness.md#fjall-comparison-baseline)).

## Decision

1. **The product depends on no outside product.** No outside product's code, dependency or name enters a product crate or Connectome. This is unchanged, and it is the ports-and-adapters rule: the product owns its ports, and nothing inside it knows who is on the other side.
2. **An adapter for an outside system lives outside the product:** in `lab/`, or in another group that `architecture.toml` marks `outside`. No product crate depends on it and no product build enables it.
3. **An adapter is named for what it adapts.** A file, module or type that adapts one outside system carries that system's name. A neutral name for code that serves exactly one system hides what the code is for.
4. **A system reached over a network joins by a definition alone:** one definition file with its connector, and no source change.
5. **A system that is a library joins by a thin adapter beside its definition.** The adapter implements the lab's one adapter trait and nothing else, holds no comparison logic, and runs in a process of its own.

## Reasons

- **Ports and adapters.** The dependency points one way, from the adapter to the product's port. Where the adapter is and what it is called does not weaken that; a product crate that names or links an outside product does.
- **Mature projects name an adapter for what it adapts.** A reader looking for the code that reaches one system finds it by that system's name. This was a reading of common practice, not a survey.
- **A definition cannot reach an embedded library.** Point 5 exists because point 4 cannot cover that case.

## What it rules out

- An outside product's name, code or dependency in a product crate or in Connectome, behind a feature or not.
- An adapter that a product crate depends on, or that a product build enables.
- A source adapter written for a system that a definition could describe.
- Comparison logic, measurement or reporting inside an adapter.

## Built and not built

Built: point 1 for the two names the check lists; point 4 for vector search over HTTP ([the lab's instructions](../../eval/lab/README.md#add-a-system)).

Not built: the lab's adapter trait and any library adapter (points 2, 3 and 5); the Fjall baseline still sits in `rrflow/kv`, which point 2 does not allow.

## Consequences

- The Fjall baseline moves from `rrflow/kv` to the lab as a library adapter. Until it does, [ARCHITECTURE.md](../../ARCHITECTURE.md) ENG-12 stays open.
- `scripts/ci/check_architecture.py` needs no change for point 1. It lists two names; Fjall is not one of them, so the check does not see the baseline.
- The lab's "no adapter named for a product" statement holds for network systems only.
- Records that state the rule link here and do not restate it.

## Rejected alternatives

- **Definition only, for every system** (the 2026-12-10 rule): leaves an embedded library with no way to join, or keeps it inside the product.
- **Neutral adapter names** (`system1`, `system2`): the name then says nothing, and the system's name still has to appear in the dependency list.

## Links

- [ADR-0010](0010-first-party-code-lives-in-this-repository.md); [ADR-0001](0001-single-engine-authority.md)
- [The development framework](../../docs/architecture/code-structure-and-conventions.md), section 2; [the plan that carries the lab work](../plans/engine-console-and-generated-interface.md)
