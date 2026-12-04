# The wall between projects: the decision

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/boundary-decisions-20261204`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 1; Gate H, H-11 (isolation and grants); the [security authority reference](../../../reference/security/authority.md#the-wall-between-projects)

**Starting revision:** `main` at `b1e610d05`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-04: everything between projects is blocked unless granted, a refused call is a typed interrupt a person answers, and grants and blocks are one reversible engine with six scopes. POAM-098 step 1; Gate H, H-11.
- **Current behavior:** authorization answers allow or deny for one principal on one resource. No type names two projects, and a denial carries nothing a client could offer a person.
- **Target behavior:** `BoundaryProfile::decide` takes a request from one project into another and returns same-project, allowed by a named rule, or an interrupt that says who asked, for what, what stopped it and which allows would let it through. Rules allow or block at five reaches and can be revoked.
- **Scope:** `rrflow/security/src/boundary.rs` and `boundary/tests.rs` (new); `lib.rs` (the module); `rrflow/db/src/address.rs` (`StoreAddress` can be written and is checked when read back, and prints as `namespace::project`); the security reference; POAM-098's note; the rrflowKV page; the workspace map.
- **Failure oracle:** `cargo test -p rrflow-security --lib boundary`.
- **Research decision:** none. The six scopes and the interrupt's fields are the owner's.
- **Trace and debug decision:** none; the function is pure and its answer names the rule that decided.
- **Stop conditions (none met):** the owner's six scopes cannot be expressed without a seventh; a decision needs storage.

## Decisions made here that the owner did not state

- **A block always wins over an allow.** The owner said default-block and zero trust; precedence between a block and a wider or narrower allow was not said.
- **Allow Once cannot block.** A crossing is blocked already.
- **A request inside one project is not decided here.** The owner's words also cover "unauthorized operations"; those stay with the principal's grants until the router exists.
- **A wildcard is a trailing `*` only.**
- **Project Wildcard reaches into the named project from any other.** "scoped to a specific project" could also mean out of it.
- **A per-project block uses the same three directions as an allow;** a block with `BiDirectionalReadWrite` stops everything on the edge.

## Placement

Framework sections 1 and 3 were read on 2026-12-04. The file is one subject, `boundary`, in the crate that owns grants. Its limits are constants beside the crate's other limits in the same style as `model.rs`; the crate has no `config` module. It uses `rrflow_db::StoreAddress` as the name of a project, so no second project type exists; `rrflow-core` cannot gain a module.

## What was read

`rrflow/security/src/lib.rs` whole; `model.rs` lines 1 to 75; `authorization.rs` lines 120 to 145; the crate's manifest; `architecture.toml`'s entries for `rrflow-db` and its users; `rrflow/db/src/address.rs` as written on 2026-12-04.

Not read: `repository.rs`, `validation.rs`, `audit.rs`, `codec.rs` and the rest of `authorization.rs`. Nothing here calls them.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrflow-security --lib boundary` | 13 passed |
| `cargo test -p rrflow-db --lib address` | 12 matched, 6 of them the address tests, all passed |
| `cargo test -p rrflow-security -p rrflow-db` | 327 passed, 0 failed |
| `cargo clippy -p rrflow-security -p rrflow-db --all-targets -- -D warnings` | clean |
| `cargo test -p rrd-engine --test direct_read_source_closure` | passed (run because pull request #553 broke it) |
| `check_architecture.py` after `workspace_map.py`, `check_code_shape.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

## Not proven, and not built

- **Nothing calls it.** No operation crosses projects, so no call is yet stopped by this wall.
- A profile is not stored; no operation grants, blocks, revokes or answers an interrupt; no run pauses and resumes.
- The whole `rrd-engine` suite was not run; this package changes nothing it compiles against except `StoreAddress`'s new derives.

## Roadmap and POA&M

POAM-098 gains a progress note and stays open.
