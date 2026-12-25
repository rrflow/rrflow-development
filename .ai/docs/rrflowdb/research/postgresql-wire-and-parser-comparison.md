# The wire library and the SQL parser for the PostgreSQL profile, compared with what the profile needs

**Status:** active external-library research; not RRFlow architecture, implementation status, or delivery authority
**Coordinate:** `rrflow://rrflow-instance/data/research/postgresql-wire-and-parser-comparison`
**Owner:** what `pgwire` and `sqlparser` supply toward rrflowDB PostgreSQL core profile 1, with the source of each statement
**Reviewed:** 2026-12-25
**How it was read:** the `sqlparser` part was measured on this machine against the profile's own cases. The `pgwire` part was read by a delegated reader through a fetcher: its crates.io record, README, `Cargo.toml`, changelog and repository listing. No `pgwire` source file was read and nothing was compiled against it. Section 4 lists what was not verified

Gate H, H-08a, asks to "evaluate pinned pgwire/sqlparser without enabling a new dependency implicitly" before either is used ([the packages](../../../../docs/roadmap/rrflow-1.0/gate-h.md#h-08-postgresql-compatibility-packages)). [The contract](../../../../docs/reference/protocol/postgresql.md#build-inputs-ownership-and-trade-offs) names both as inputs to evaluate, not as decisions. This record adds no dependency and decides nothing.

## 1. `sqlparser` 0.62.0, measured

The workspace already locks `sqlparser` 0.62.0 (Apache-2.0, published 2026-05-07, repository `apache/datafusion-sqlparser-rs`), because DataFusion uses it. No product crate names it directly.

Every statement of [the profile's cases](../../../../eval/compatibility/postgresql-core-1/profile.toml), setup included, was given to `Parser::parse_sql` with `PostgreSqlDialect`:

| Statements | Count |
|---|---|
| In the cases | 738 |
| Parsed | 730 |
| Not parsed | 8 |

The eight it did not parse:

| Statement | What the reference answers | What follows |
|---|---|---|
| `SELEC 1` (twice), `SELECT 1 FROM`, `SELECT (1 + 2`, `SELECT 'unterminated` | syntax error, `42601` | Correct: these are the syntax-error cases. The parser reports a line and column; the profile needs PostgreSQL's character position, which must be derived |
| `DO $$ BEGIN NULL; END $$` | runs | The profile refuses it with `0A000`. The parser calls it a syntax error, so it must be recognised before parsing or the refusal carries the wrong code |
| `REINDEX TABLE t` | runs | The same |
| `PREPARE TRANSACTION 'held'` | `55000` on this reference | The same |

Three statements parsed that the reference refuses as syntax errors (`42601`):

| Statement | Why the reference refuses it |
|---|---|
| `INSERT INTO t VALUES (1, 'a', 'extra')` | more values than columns |
| `INSERT INTO t VALUES (1, 'a') ON CONFLICT DO UPDATE SET v = 'b'` | `DO UPDATE` needs a conflict target |
| `SELECT v FROM a UNION ALL SELECT v, v FROM b` | the two sides have different numbers of columns |

So a successful parse is not PostgreSQL's acceptance: these three need checks after parsing that answer with the reference's code.

What the measurement does not show: whether the tree the parser builds keeps everything the profile's meaning needs (for example the difference between `varchar(5)` and `varchar`, or a quoted identifier's case), and how deep a statement may nest before the parser's own recursion guard ends it. The contract's allowlist of admitted tree nodes is the work that answers the first.

## 2. `pgwire`, read

| Fact | Value | Source |
|---|---|---|
| Newest version | 0.44.0, published 2026-12-20 | crates.io |
| Licence | MIT or Apache-2.0 | crates.io, `Cargo.toml` |
| Rust version required | 1.89, edition 2024 | `Cargo.toml` |
| In this workspace's lockfile | no | `Cargo.lock` |
| Fuzz targets in its repository | none found: no `fuzz` folder among `.github`, `examples`, `pgbench`, `src`, `tests`, `tests-integration` | repository listing |

Against the profile's wire and authentication rows, by its README's own checklist:

| The profile needs | `pgwire` says |
|---|---|
| Protocol 3.0; 3.2 negotiated down or refused | 3.0 and "3.2, Postgres 18" both listed as done |
| TLS | done on Tokio, through `rustls` |
| SCRAM-SHA-256 and SCRAM-SHA-256-PLUS | both listed as done. 0.43.0 fixed which hash channel binding uses and 0.44.0 fixed two faults in its SCRAM client, so this part changed within the last month |
| No cleartext or MD5 password mode | it offers both; the listener would have to leave them unused |
| Simple query | done |
| Parse, Bind, Describe, Execute, Sync | done. Close and Flush are not in the README's list |
| Portal suspension | not in the README; its changelog mentions row limits in 0.33.0 |
| Cancellation | done |
| COPY in and out | done in the server API |
| Error and notice responses | done |
| Binary values | "implemented in `postgres-types`", a crate this workspace already locks |

What adding it would bring in, by its `Cargo.toml`: always `derive-new`, `bytes`, `thiserror`, `smol_str`, `lazy-regex`, `ryu`; for the server API also `tokio`, `tokio-util`, `futures`, `async-trait`, `rand`, `md5`, `hex`, `postgres-types`, `serde_json`, `pg_interval`, `ppp`, `ipnet`; and for TLS and SCRAM one of two cryptography backends, `aws-lc-rs` (its default, with a native library) or `ring`, with `tokio-rustls`, `x509-cert`, `stringprep` and `base64`. Which of these the workspace already locks was not compared.

## 3. What this leaves to decide

These are the session's observations, for the decision H-08e makes:

- **The parser can be reused.** It already is in the lockfile and reads 730 of 738 statements. It needs three things around it: recognition of the statements the profile refuses but the parser does not know, PostgreSQL's own checks after a parse, and positions in characters.
- **The wire library is a real candidate and a moving one.** It claims every wire feature the profile lists except Close, Flush and portal suspension, which its README does not mention. It released three versions in the month before this record, with fixes in the authentication the profile requires.
- **It has no fuzz targets**, and the contract asks for fuzzability before a dependency is added. Fuzzing would be RRFlow's to write, over frames it bounds before `pgwire` sees them.
- **Its default cryptography backend links a native library.** The contract's "pure Rust database" claim is about the kernel, and it requires the release audit to list native cryptography separately; the `ring` backend is the other choice.
- **The alternative** is to write the message codec in `rrd-server`. The profile's wire surface is small and fixed (protocol 3.0 and the messages the profile's wire row names), and the cases in the executable specification would test either choice the same way.

## 4. Not verified

- No `pgwire` source was read; every `pgwire` statement above is its own README, manifest or changelog.
- Nothing was compiled against `pgwire`, so its Rust-version requirement was not tried against this workspace's toolchain.
- Close, Flush and portal suspension in `pgwire`: absent from its README, not looked for in its source.
- The seven pinned clients were not run against anything built on `pgwire`.
- The crates.io record for `pgwire` came back cut short; the newest version was taken from the part read in full.
