# A machine-readable capability coverage list, starting with rrflowQL beside SurrealQL

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/capability-coverage-list-20261205`

**Owner:** second increment of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md); the list's format is owned by [capability coverage](../../../reference/components/capability-coverage.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `29e41a6` (`main` at `bea3c2c` plus the [first increment](schema-revision-checks-current-data-20261205.md)).

## Why

- Owner, 2026-12-05: "we want this properly establishing requirements where we have our internal build where we can toggle UI for easily absorbing visually and identify and ensure rrflowQL is properly covering and fully established to compete and provide its fully capabilities, rrflowMX is next and will ensure it has all of surrealMX and rrflowTX is our time".
- The only existing comparison, [the SurrealDB capability inventory](../../../research/surrealdb-capability-inventory.md), compares families, not statements, and is prose: nothing fails when a capability it claims loses its test, and no view can read it.

## Change brief

- **Current behaviour:** no record says, per SurrealQL capability, whether rrflowQL has it, what proves it and what closes it.
- **Target behaviour:** `docs/reference/components/capability-coverage.json`, one row per capability with status, proving test and closing increment, in a documented format that rrflowMX and rrflowTX sections join without a format change; a CI check that fails a row whose proving test is gone.
- **Scope:** the list, its format page, its index row, `scripts/ci/check_capability_coverage.py` and its tests, and two lines in each of the two "Check that every test name CI selects still exists" steps of `.github/workflows/ci-reusable.yml`. No engine code. No Connectome view: that is the next package, in Connectome's own repository.
- **Failure oracle:** `scripts/ci/test_capability_coverage.py` builds a valid list and breaks it one rule at a time; each break must fail, and the repository's own list must pass.
- **Research decision:** SurrealQL's statement list read at https://surrealdb.com/docs/surrealql on 2026-12-05; rrflowQL's surface read from `rrflow/ql/src/syntax.rs` and `rrflow/ql/src/syntax/ast.rs`; every proving test located by name with `grep`.
- **Trace and debugging decision:** none; a static check.
- **Stop conditions:** a capability whose status cannot be shown by a named test is recorded as partial or missing, never built.

## What the list says on 2026-12-05

rrflowQL against SurrealQL 3.2.4, 56 rows: 16 built, 15 partial, 23 missing, 2 rejected.

- **Built:** filters, logic, ordering, paging, counting, projection, EXPLAIN, bi-temporal reads, reads by identity and by identity range, time series and geo, transactions, unique values, schema changes checked against data, traversal, GraphQL.
- **Partial, with the increment that closes each:** field types, required fields, strict tables, edge endpoints and on-delete are enforced but not declared in rrflowQL (I4); recursive paths, traversal into joins and record links (I6); one-word full-text and its analyzer (I10); live queries and row and field policy (I9); parameters, budgets, writes and index operations exist outside the language (unassigned).
- **Missing:** value checks and richer types (I5), GROUP BY and aggregates (I8), edge filters, patterns and shortest path (I6), nearest-neighbour, hybrid search and vector functions (I7), and, unassigned, defaults, events, user functions, parameters, sequences, subqueries, computed fields, the function library, control flow, introspection, HTTP endpoints, file buckets and extensions.
- **Rejected:** namespaces and databases (RRFlow scopes by project and domain, POAM-098).
- **Corrected on 2026-12-07:** this list first also rejected users and access methods, saying RRFlow does no auth. No owner words said that. The owner said on 2026-12-07 that RRFlow has its own logins, passwords and accounts ([owner direction](../../../roadmap/access-and-query-owner-direction-20261207.md)); the row is now missing.

## Verification

| Command | Result |
|---|---|
| `python3 scripts/ci/test_capability_coverage.py` | 12 tests, OK |
| `python3 scripts/ci/check_capability_coverage.py` | the list matches its format and the code |

## Not covered

- The check proves each proving test exists, not that it passes or that it proves the row; a reviewer judges the row.
- rrflowMX against SurrealMX and rrflowTX are empty sections until measured.
- The Connectome development view that reads the list is not built.
