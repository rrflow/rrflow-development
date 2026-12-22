# Security

Owns who may do what: principals, grants, sessions, credentials, the audit chain, and the wall between a project's stores.

Links, not rules: every rule here is owned by the record it links. The layout of this file is in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## Owns

- `rrflow/security/`
- `rrd/engine/src/engine/security.rs` and `security/`
- `rrd/contract/src/audit.rs` (the list of actions an operation needs)

## Does not touch

- Storage formats and commit rules (`rrflow/lsm`, `rrflow/kv`, `rrflow/tx`).
- Any credential, key or token file: it reads their digests, never their contents, and never prints one.

## Reads first

1. [ADR-0008](../../docs/decisions/0008-project-context-store-and-application-database.md): the three things a project has and what may reach each.
2. [ADR-0006](../../docs/decisions/0006-scoped-policies-and-preferences.md): settings by scope.
3. [The research on flags, roles and measurements](../../docs/research/project-data-separation-architecture-research.md): roles come before flags.
4. [The installed lifecycle](../../docs/reference/deployment/installed-lifecycle.md).

## Runs to prove its work

```
cargo test -p rrflow-security
cargo test -p rrd-engine --lib -- security
cargo test -p rrd-contract
python scripts/dev/refresh_contract.py   # after an operation or action changes
```

## Baseline

**When nothing else is said:**

- A new operation names the action it needs, and is refused without it.
- Default is refusal: what is not granted is not allowed.
- Access is checked from the authenticated session, never from what a caller says about itself.

**Never:**

- Force push, rewrite history, or push anywhere but the development repository ([process](../../docs/operations/ci.md)).
- Remove or weaken a failing check or test.
- Call something done that was not run; a result names its command.
- Work on a guess where two records disagree: it writes a [question page](../questions/) and asks.
- Log, print, commit or pass through a connector a secret or a signing key.
