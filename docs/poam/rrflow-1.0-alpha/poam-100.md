# POAM-100 — a client example does not link on Windows in a debug build

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-100`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-04 on the owner's Windows machine, on `main` at `c7676cbeb` and on the branch then in work. `cargo build -p rrd-client --example sdk_conformance_server` in the default debug profile ends with:

```text
LINK : fatal error LNK1140: limit exceeded for program database; link with /PDB:NONE
```

The example links `rrd-server` and through it the whole engine; its debug information is larger than the Microsoft linker's program database allows.

## Impact

`cargo test -p rrd-client` builds examples, so on Windows it stops before any test runs. The tests themselves pass when run with `--lib --tests`. Candidate CI builds on Linux and is not affected, which is why no gate shows it. Whether the Windows lanes of the full matrix build this example in a debug profile was not checked.

## Remediation

One of: the example's debug information is reduced (a profile override for that target, or split debug information); or the example becomes a test-support binary built in the profile the SDK conformance run already uses. The choice needs a look at how `scripts/ci/run_sdk_conformance.py` builds it.

## Owning gates

J-01 owns candidate CI and the developer build.

Roadmap owner: [Gate J](../../roadmap/rrflow-1.0/gate-j.md).

## Closure evidence

None yet. Closure needs `cargo test -p rrd-client` to build and run on Windows in the default profile.
