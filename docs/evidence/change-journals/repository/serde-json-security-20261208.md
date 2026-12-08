# Remove the two known serde_json findings from the development lockfile

**Status:** active change evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/serde-json-security-20261208`
**Owner:** the [candidate CI pipeline](../../../operations/ci.md#candidate-chain); dependency security prerequisite, not an alpha capability claim.
**Starting revision:** development `main` at `4cb94da12e04e133488e1e410991bf6e71e5d0ff`.

## Change brief

RRFlow resolved serde_json 1.0.151. The lockfile now resolves 1.0.157. The only dependency-entry changes are its version, checksum, and a reference to the already locked foldhash 0.2.0. No manifest, code, configuration, or audit policy changes. Stop if either target advisory remains, any other advisory ID changes, or another package version changes. PRs #570 and #571 edit different lockfile entries; neither changes the serde_json package entry.

## Verification

- Reviewed the exact Cargo.lock diff, repository AGENTS.md workflow, change-authoring procedure, and PR template. The upstream provenance is [RustSec 0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html), [RustSec 0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), and [serde_json 1.0.157](https://github.com/serde-rs/json/releases/tag/v1.0.157). No upstream code copied or adapted.
- `cargo update -p serde_json --precise 1.0.157` produced the targeted lockfile change. The baseline lockfile at the preparation commit is identical to the lockfile at the starting revision above.
- `cargo deny --locked --all-features check advisories`: the before/after advisory IDs differ only by removal of RUSTSEC-2026-0649 and RUSTSEC-2026-0650. The whole advisory check still fails on existing findings; they are not suppressed or changed here.
- `cargo metadata --locked --all-features --format-version 1`: passed; one resolved serde_json version, 1.0.157.
- No runtime trace, load measurement, or defect payload: the change is a dependency pin and the direct oracle is the locked graph and advisory audit. Workspace tests, installed lifecycle, and deployment were not run locally. Candidate and merge-group checks are the next evidence; no roadmap or POA&M status changes.
