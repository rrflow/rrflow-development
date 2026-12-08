# POAM-101 — every HTTP request writes and syncs an audit record before it answers

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-101`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-08 on `main` at `a724c89` (release build of `rrflow`, Linux x86_64, 4 CPUs), with the [internal build](../../operations/internal-build.md) and `strace` on a served engram:

- A `GET` to a path that does not exist answers `404` in 1.4 to 2.1 ms on loopback; connecting takes 0.1 ms. During that request the server writes a 6 KB batch to its log, calls `fdatasync` (0.59 ms), and the request thread waits on it before writing the response.
- In one small measurement run, 79 HTTP requests, most of them reads, caused 217 `fdatasync` calls.
- The cheapest call, `GET /v1/capabilities`, has a p50 of 2.8 ms and a p95 of 3.3 to 3.5 ms across [twelve baseline runs](../../evidence/console-baselines-20261208/README.md); a point read by identity has a p50 of 3.5 ms.

The writes come from the invocation audit: `rrd/server/src/http/router.rs` calls `record_public_invocation` for every public and unknown request, `rrd/server/src/http/envelope.rs` calls `record_invocation_failure` for every rejected one, and both append through `rrd/engine/src/engine/invocation.rs` (`append_invocation_audit`) before the response is returned.

## Impact

Every request, a read or a 404 included, pays a durable write and a disk sync, so no read can answer faster than the disk syncs, reads grow the log, and an unauthenticated caller can make the engine write and sync by sending requests to paths that do not exist. This floor is under every number the internal build measures.

## Remediation

Not chosen; it needs the owner's decision on what an audit record must survive. Candidates, each to be measured with the internal build before and after: group-commit audit records so many requests share one sync; keep reads' audit records in memory and make them durable with the next write or on a short interval; record unknown-path 404s as a counter rather than a durable record.

## Owning gates

H-05 owns causal evidence and audit. The related records are [POAM-029](poam-029.md), [POAM-030](poam-030.md) and [POAM-049](poam-049.md).

Roadmap owner: [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

None yet. Closure needs a read and a 404 that do not wait on a disk sync, measured with `rrflow-lab-console`, and the owner's accepted durability rule for audit records.
