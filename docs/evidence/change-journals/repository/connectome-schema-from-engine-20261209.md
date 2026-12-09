# Connectome reads the schema from the engine and carries no engine crate

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-schema-from-engine-20261209`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

## Change brief

**Baseline:** engine `main` at `d42d109`, with Connectome pinned at `55230dea`.

**Why:**
- The owner, 2026-12-07: "GET THE FUCKING SURREAL CODE AUTHORED AS RRFLOW GET IT HTE FUCK OUT OF CONNECTOME".
- Connectome pull request 159 merged as `5b46c2ac`. This change moves the engine's pin to it, as [the checkout contract](../../../reference/client/connectome.md#repository-checkout) asks: "a bounded RRFlow change advances the pin with its integration evidence".

**Current behaviour:** the engine pins Connectome at `55230dea`. That tree links the engine's `rrflow-ql` and `rrflow-core` crates into Connectome's desktop process to parse schema text, and with them four more engine crates.

**Target:** the pin is `5b46c2ac`, Connectome `main` with pull requests 138, 139, 141 to 149, 153 and 155 to 159 merged.

**Failure oracle:** the development gate fails on the new pin, or Connectome's `src-tauri/Cargo.toml` at the pin names an engine crate other than `rrd-client` and `rrd-contract`.

**Stop conditions:** none reached.

**Research decision:** read Connectome's `src-tauri/Cargo.toml`, `docs/native-client-requirement.json` and `docs/inherited-capability-parity.json` at `5b46c2ac`. The engine side is pull request 587, merged as `d42d109`.

**Trace and debugging decision:** none.

## Verified for the record

**Engine pull request 587**, merged as `d42d109` after the development gate passed: rrflowQL answers `FROM schema:table`, `schema:domain` and `schema:category` with one row per declared table, domain and category at a known cursor.

**Connectome pull request 159**, merged as `5b46c2ac` on 2026-12-09 after every CI job passed: the three native jobs, the frontend build and render smoke, and the RRFlow SDK and RRD process integration run against a live RRD.

*What changed in Connectome between the two pins* (`git diff --shortstat 55230dea 5b46c2ac`): 139 files, 7,518 lines added, 1,215 removed.

*Pull request 159:*
- the schema view, database view, designer, record rules and documentation examples read `FROM schema:*` rows through the public query operation, not a parse of the schema text;
- `rrflow-ql` and `rrflow-core` are gone from `src-tauri/Cargo.toml`, which names only `rrd-client` and `rrd-contract`, both pinned to engine `760d5e16`; six engine crates left Connectome's lock file;
- the diagram gains an index editor for lookup, full-text and count indexes.

*Connectome's ledger at `5b46c2ac`, 348 inherited capabilities:* 173 native, 56 partial, 6 with engine support and no native UI, 5 missing, 85 the engine cannot do, 23 not applicable. Inherited dependencies: 0.

*Engine change:* the `connectome` gitlink, `55230dea` to `5b46c2ac`. No engine code changed.

## Checks not run

- The engine's own suite was not run locally for a pointer move; the development gate runs it.
- Two Connectome integration tests need CI's staged sidecar and a stamped build revision; they ran only in Connectome's CI.

## Left open

- The engine has no operation to drop or rebuild an index, and no record-reference field type.
- A refused query reports no structured parse offset, so the editor cannot underline the error reliably.
