# POAM-103 — accounts and access cannot be changed through the public contract, and no account has a password

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-103`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-11 on `main` at `bfb8e4eff`. The owner's direction of 2026-12-07 is that RRFlow has its own logins, passwords and accounts, with record users, JWT access, system access with RBAC and bearer access ([record](../../roadmap/access-and-query-owner-direction-20261207.md)).

- The security authority (`rrflow/security/src/model.rs`: principals, roles, grants, data policies, identity bindings, token issuers) is changed only by `RrdEngine::replace_security_authority` (`rrd/engine/src/engine/security.rs`). The endpoint catalogue has no operation that reaches it, so no client, SDK or Connectome screen could add, change, disable or remove a principal, a role, an issuer or a binding when this was observed.
- No account record, password verifier or sign-in by name and password exists. A session is opened with a machine key or a token RRD signed itself.
- A token from another issuer is accepted only with a shared HS256 key; there is no asymmetric signature and no key-set address.
- No operation says what the calling session may do, so a client cannot disable an action its principal is not granted.
- No person can sign up as a record with table and field permissions.

Reading the authority is built: `access-read`, since 2026-12-11. So is changing roles, the roles a principal holds and whether a principal may sign in: `access-preview` and `access-apply`, the same day. Adding or removing a principal, rotating a credential and changing an issuer or a binding are not.

## Impact

22 capabilities of Connectome's conversion ledger wait on this ([plan, group 1](../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#51-accounts-and-access-22-rows)). An operator manages access only by editing the authority from Rust.

## Owning gates

H-06 owns the client over the public engine and waits on this. The accounts-and-access packages of the [conversion engine-packages plan](../../roadmap/connectome-conversion-engine-packages-engineering-plan.md) own the remedy.

Roadmap owner: [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

None yet. Closure needs, each over HTTP against a served engram: a principal added, changed, disabled and removed by preview and apply, with the last administrator's removal refused; a sign-in by name and password that returns a session; a token from an issuer with an asymmetric key accepted; the calling session's permissions read; and a record user registered and held to its table and field permissions.
