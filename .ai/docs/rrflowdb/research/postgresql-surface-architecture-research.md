# The PostgreSQL surface: architecture research

**Status:** active research; it ranks ways to build and decides nothing
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/research/postgresql-surface`
**Owner:** research on one question, 2027-01-01; a decision is the owner's and is held by a decision record
**Method:** researched independently from 3 sides (primary-sources, trend, fit), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](../../../workflows/research/README.md))

## Question

ADR-0007 fixes the architecture: SQL is a second front end on the one planner, execution, transactions and stores; no PostgreSQL code or dependency; what is outside the profile fails closed; embedded as well as served. The contract fixes the profile (PostgreSQL 18 behaviour, protocol 3.0) and Gate H fixes the package order (H-08a to H-08h: values and catalogue, transaction semantics, lowering, then the wire). H-08a has 189 cases and a locked reference; the engine answers none of them, because no listener exists. What this decision chooses is what those records leave open: which pieces the project writes and which it takes as locked libraries (the research of 2026-12-25 left the wire codec and the SQL parser to H-08e), how SQL lowers into the plan rrflowQL already produces, what catalogue real clients read, which isolation levels can be offered honestly, and where the in-process form of ADR-0007's point 4 enters the order.

## In brief

Put SQL inside the engine first, as one session: the part that takes a statement, fills in its values and returns rows. A program calls it directly, with no server, and PostgreSQL's recorded answers judge it package by package. The network listener comes last and only carries bytes to that session. Write its message handling (the wire codec) in this project: the library for it, pgwire, had eight breaking versions in 2026 and two serious security notices since November. To read SQL text, use the sqlparser library behind one module. The largest work is neither of these: today's query plan cannot hold ordinary SQL.

When this was written none of it was alpha work; since the evening of 2027-01-01 tables, rows and SQL are part of the baseline ([ADR-0016](../../../decisions/0016-the-application-database-comes-first-as-a-library.md)). Four points need your word: a package in Gate H for opening the database inside a program; whether SERIALIZABLE, the strictest separation between transactions, is offered, because two records disagree; whether the .NET client's start-up queries are in scope; and a second, weaker stored password check for PostgreSQL sign-in, because three of the seven clients' source code refuses ours. Nothing was compiled and no client was run.

## What the check changed

9 confirmed, 1 refuted; the ranking holds.

The order of the eight options holds without K2's conclusion. Option 1 then rests on the contract (postgresql.md:76-81) and the embedded form in modes.md:52, which are stronger than the two tests. Five sentences in the ranking need correcting.

1. Option 1, 'Two architecture tests already force the boundary': they do not. A SQL parser or pgwire added to rrd-server would pass both. If a machine is to hold this boundary, a new rule is needed.

2. Option 2, 'Turso's server on pgwire is still 2,566 lines outside its test paths': wrong by about half. At the commit with 2,566 lines, a test module starts at line 1,198 of the same file, so the server is about 1,200 lines. It has no sign-in, TLS, cancel or row limit, so it is not a like-for-like size either.

3. Options 2 and 4 are closer than the text says; this is the weakest step in the ranking. My rough count leaves out test modules and test folders and includes comments and blank lines. Library users: SpacetimeDB 586 (simple query and plain-text password only), Turso 1,201, GreptimeDB 7,593 (a large part is COPY). Own codecs: RisingWave 4,998, Readyset 5,022, Materialize 5,257 plus 1,173 shared. Option 2 stays ahead because of the limits (K7) and the release and advisory pace (K6), not because of size. The measurement the ranking names as its turning point has not been made. Because option 1 puts the wire last, this choice can stay provisional until H-08e. Choosing an own codec also means amending postgresql.md:308, which names pgwire with an in-repository adapter.

4. Option 1, 'it keeps Gate H's order': not entirely. H-08e must show all seven clients connecting, but Npgsql reads the catalogue at connect, and the catalogue work is H-08f, which itself requires H-08e. Part of the catalogue has to move into H-08e or earlier.

5. Option 5 counts Npgsql's catalogue reads against itself alone, but the gap meets every option. Either the profile admits three more tables and one correlated subquery, or Npgsql runs with type loading off and the support report says so. That is a change to the contract, so it is the owner's to decide.

Version pins that have aged, with no effect on the order: PostgreSQL 18.7 was released on 2026-11-12 (the profile locks 18.6), and Npgsql 11.0.0 on 2026-11-20 (the profile selects 10.0.3).

Corrected statements:

- The two tests are described correctly, but the conclusion does not follow from them. The first test limits only rrd-server's workspace crates to rrd-contract and rrd-engine. The second forbids eleven named crates as direct, non-dev dependencies of rrd-engine. Neither would stop a registry SQL parser, or pgwire, from being added to rrd-server. What puts parsing and binding in rrflow-ql behind rrd-engine is the contract (docs/reference/protocol/postgresql.md:76-81). That contract also gives the wire module more than framing: it holds connection-local statement and portal handles, and the listener does sign-in and runs the wire state machine (line 51).

## Options, ranked

The order and its reasons are as they were before the check; read them with the section above.

### 1. One SQL session inside the engine first, which a program calls directly; the network listener is its last user (also covers in-process-open-first)

All three researchers put the in-process form before the listener, and it keeps Gate H's order. Two architecture tests already force the boundary: rrd-server may use only rrd-engine and rrd-contract, and rrd-engine may hold no network library. PostgreSQL's recorded answers are files, so they can judge the session from H-08b on, one package at a time. It gives ADR-0007's point 4 (the database opens inside a program, with no server) the place that H-08 lacks. It combines with option 2 and does not compete with it. The new work it carries: a typed plan that can hold SQL, transaction state kept in the engine so that a transaction is one durable commit, and an installation rule for a second program that opens the store.

**Where it is heading.** Rising. Here: SQLite-like use is in the owner direction record on 2026-12-21, 12-25, 12-26 and 12-27, while the PostgreSQL clients were put off on 2026-12-26; rrflowQL's first writing statements landed on 2026-12-29. Outside: PGlite, PostgreSQL built to run inside a program, reported 10,048,112 weekly downloads on 2026-06-25, up from 1 million just over a year before. That is the vendor's own figure, and it shows demand, not that a new engine can meet it.

**First step here.** Record now: the plan .ai/docs/rrflowdb/plans/postgresql-sql-session.md, naming every file. Proposed places: rrd/engine/src/engine/sql.rs with sql/ beside it (session, statement, portal, transaction, config, tests), and rrflow/ql/src/sql.rs with sql/ beside the existing graphql/. The plan puts two changes of Gate H's text to the owner: recorded cases answered in process as an exit of H-08b to H-08d, and a package for the in-process open between H-08d and H-08e. First code, only when the owner opens H-08: in lab/compatibility/src/target.rs give Provision a second way to provide a case's database, because the profile refuses CREATE DATABASE, and let run_case in lab/compatibility/src/session.rs take answers from something other than a network client. Then add rrd/engine/tests/postgresql_core_profile.rs, with the lab crate as a test-only dependency.

**Proof.** From : cargo test -p rrd-engine --test postgresql_core_profile -- --nocapture (new) prints how many of the 145 required cases the session answers as the locked PostgreSQL 18.6 did: 0 today, rising with H-08b, H-08c and H-08d. Cases about login and TLS stay open until the listener. rrflow-compatibility run against the served engine still says 179 unimplemented until then, so an in-process pass is never shown as compatibility.

### 2. The project's own wire codec in rrd-server, and the locked SQL parser behind one conversion module

Each researcher puts it first among the ways to build the wire. The surface is small and does not move: 42 messages by one count, over protocol 3.0, which clients still request by default. The hard part is the session behind the messages, and a library does not remove it: Turso's server on pgwire is still 2,566 lines outside its test paths. With an own codec the profile's limits hold from the first byte, and no package is added for the wire, TLS or sign-in. The parser reads 730 of the 738 recorded statements and keeps names, type lengths and parameters; the error positions it lacks come from its tokens. Two conditions: fuzz targets belong to the package, and pgwire's own faults of October to December 2026 become its first cases.

**Where it is heading.** Steady. Last changes to systems' own codecs: RisingWave 2026-12-23, Readyset 2026-12-22, Materialize 2026-12-15, CockroachDB's public repository 2026-05-29; Materialize added fuzz targets on 2026-07-03. The protocol stands still: 3.2 came with PostgreSQL 18 (2025-09-25), and libpq 19 (2026-11-19) still asks for 3.0.

**First step here.** Record now: the decision record, next free number in .ai/decisions/, listed in its index and linked from .ai/docs/rrflowdb/decisions.md and the owner direction record. In the same change correct lines 308 and 309 of docs/reference/protocol/postgresql.md: RRFlow writes the codec and pgwire is only measured against it; the parser is in the lockfile but no build compiles it. First measurement, outside the product and without any client: give the 738 statements and the 50 recorded error positions to the parser, and write the result into .ai/docs/rrflowdb/research/postgresql-wire-and-parser-comparison.md. First code, at H-08e: rrd/server/src/postgresql.rs with postgresql/frame.rs beside it, which refuses a frame by its declared length before it allocates. Only the sql/ folder of option 1 in rrflow/ql names the parser.

**Proof.** The comparison record shows how many of the 50 positions match and that no type length, quoted name or parameter is lost. At H-08e a test sends a frame that declares 1 GiB and prints the refusal with the memory used, and rrflow-compatibility run --profile eval/compatibility/postgresql-core-1 --target eval/compatibility/postgresql-core-1/targets/rrflow.toml --out <new folder> reports the wire cases as pass over the network.

### 3. An in-repository parser for the profile, written again from the studied parser family (covers adapted-parser and own-codec-forked-parser)

The way on if the locked parser falls short: write the profile's grammar in rrflow/ql behind the same module, and remove the library in the same change. Four Rust systems keep a changed copy of this parser, so the route is proven. Here the rules forbid copying a crate tree, so it would be written again from studied behaviour. It is not needed now. Its main reason was to escape the query library's release schedule, and one researcher's measurement says that no build here takes the parser through that library.

**Where it is heading.** Steady to rising. Materialize took this route in 2019; RisingWave's copy last changed on 2026-12-30; GreptimeDB and Readyset name copies of their own. The published parser broke its interface on 2026-09-13 (0.63.0) and 2026-11-09 (0.64.0), and a rewrite with another tree, proposed on 2026-11-09, was still open on 2026-11-24.

**First step here.** No product code. Run option 2's parser measurement on sqlparser 0.62.0, 0.63.0 and 0.64.0 and add the three columns to section 1 of .ai/docs/rrflowdb/research/postgresql-wire-and-parser-comparison.md. Keep the seam: only rrflow/ql/src/sql/ may name the parser, so a later replacement changes one folder.

**Proof.** The table shows, for each version, the statements parsed, the tree fields that changed and the positions that match the reference. The option is taken up only if a position, a type length or a quoted name cannot be recovered.

### 4. The pgwire library behind an adapter in rrd-server

It has every wire feature the profile names, which settles the question left open on 2026-12-25, but as shipped it crosses the contract. After login one message may be about 1 GiB against the profile's 16 MiB. A result is held whole in memory when the client sets no row limit. Invalid text is replaced and not refused. Its sign-in asks for a stored key that rrd-server may not read. An adapter would replace its loop, its stores and its sign-in. It moves ahead of option 2 only if the measurement shows an adapter under half the size of an own codec that still enforces the limits. If any part is used, use the message layer alone: 6 added packages against 19.

**Where it is heading.** Rising in use, unsettled in form: 1,874,116 recent downloads, 26 releases and eight incompatible minor versions in 2026, and high-severity advisories on 2026-11-09 and 2026-12-30. Adopters lag behind: GreptimeDB asks for 0.42.2, SpacetimeDB and Corrosion for 0.37, Turso for 0.36.

**First step here.** No product code and no change to the workspace lockfile. In a scratch crate outside the repository, with its own lockfile, build pgwire 0.45.0 with the ring feature on Rust 1.99.1 behind a stub server, send it the frames and queries of the codec measurement below, and write the result into section 2 of .ai/docs/rrflowdb/research/postgresql-wire-and-parser-comparison.md, which still describes 0.44.0.

**Proof.** The record holds the build log, the list of added packages, the peak memory for a declared 1 GiB frame and for a 1 GiB result without a row limit, and the adapter's line count. A search for pgwire in Cargo.lock still finds nothing.

### 5. A thin listener for real clients before values, transactions and lowering

As an order it conflicts with the records: H-08e requires H-08c and H-08d, the dependency spine says a wire-only server cannot skip those exits, and the owner put the PostgreSQL clients off on 2026-12-26. It also stops short: Npgsql as shipped reads pg_proc, pg_range and pg_enum at connect, which the profile does not list. Its method is right and is kept: record what real clients send to the locked reference, then prove with those clients. Recording needs no change of order; it is the open part of H-08a.

**Where it is heading.** Rising as a way to prove: Turso since 2026-07-16; Doltgres from about 96% to 99% of the SQL logic tests by 2026-07-10. Falling as an order here: the spine refused a wire-only server by 2026-12-08, and the clients were put off on 2026-12-26 and 12-27. The trend lens itself calls the evidence for wire-first weak.

**First step here.** Do not reorder. When the owner asks for the clients, give the five unlocked ones an artifact and a sha256 in eval/compatibility/postgresql-core-1/reference.lock.toml, and add a trace command to lab/compatibility/src/command.rs that records each client's statements and bytes against the locked 18.6 image. Until then, put the scope question on the page named in option 7: widen the catalogue by three relations and admit the .NET client's subquery, or pin that client with type loading off.

**Proof.** From : cargo run -p rrflow-lab-compatibility -- check --profile eval/compatibility/postgresql-core-1 no longer prints 'clients selected but not locked by digest', and the trace of each client can be opened. The Npgsql trace shows which catalogue relations it reads.

### 6. An own SQL parser written from nothing, beside rrflowQL's

It costs the most and no recorded case needs it. rrflowQL's own grammar, for a smaller language, is already 5,605 lines. The positions and error codes it would give directly can come from the locked parser and its tokens, and 738 statements are too few to prove a new grammar against PostgreSQL's. Its one real gain, a grammar that a client's editor could share, is also open to option 3.

**Where it is heading.** Mixed. Away from it in small teams: Readyset moved off its own parser between 2026-07-08 and 2026-11-05, and Turso deleted one on 2026-12-08. Towards it at large scale: DuckDB 2.0 made its own grammar the default (2026-08-20).

**First step here.** None, unless option 2's parser measurement fails and option 3 is refused. Then the first file is the grammar's test in rrflow/ql/src/sql/, fed with the 738 statements and the 50 recorded positions and written before the parser.

**Proof.** That test prints, statement by statement, where the new parser and the reference disagree. It replaces the library only when the list is empty.

### 7. Offer only REPEATABLE READ at first (one fixed snapshot for each transaction) and refuse the other levels

It answers another question, how strictly transactions are kept apart, so its rank is not against options 1 to 6. It is honest, and two new systems do it. But it narrows the contract: READ COMMITTED is the required default, and cases 004, 007 and 016 to 018 ask for it and for bounded waits on a held row. Even this level is not free: case 006 expects the conflict at the UPDATE, and the engine reports it at commit today. Only the owner can narrow the profile, and the mechanism belongs to the commit-path decision.

**Where it is heading.** Rising among new engines: Turso's front end (from 2026-07-16) and Aurora DSQL serve this one level. The other way: CockroachDB added READ COMMITTED for applications that cannot be changed, and a PGConf.EU working group (2025-11-19) lists all three levels as required.

**First step here.** A page .ai/questions/2027-01-01-postgresql-surface.md that says in plain words what disagrees: DEC-9 says every PostgreSQL level is offered, SERIALIZABLE included; the contract, H-08c and cases PG1-TRANSACTIONS-019 and 020 refuse it; the owner direction record (line 118) leaves it open. Three choices, each with its cost: the contract as it stands, one level first, or every level.

**Proof.** The page holds the owner's answer and names the record that now states it. After H-08c, two sessions run the 21 transaction cases in process, and a request for a level that is not offered answers 0A000.

### 8. PostgreSQL's own parser as a library (pg_query), or a Rust translation of PostgreSQL

Excluded, and listed so that it is not proposed again. It would give PostgreSQL's exact acceptance and error positions, but both contain or derive from PostgreSQL's code, and pg_query builds C. ADR-0007's point 2 and the pure-Rust rule exclude them. The one relative those rules might admit is squawk-parser, written in Rust for a linter; its tree was not assessed for this use.

**Where it is heading.** Rising elsewhere: pg_query shows 3,476,845 recent downloads and 54 dependent crates, with version 18.1.0 on 2026-10-27.

**First step here.** Write the exclusion and its reason into this decision's research record, .ai/docs/rrflowdb/research/postgresql-surface-architecture-research.md. If a parser made for PostgreSQL is wanted, add squawk-parser 2.77.0 as one more column to option 2's measurement.

**Proof.** The record names the avenue and the rule that excludes it. A search for pg_query in Cargo.lock finds nothing, as today.

## Settled already in this repository

- ADR-0007 fixes the shape: SQL is a second language in front of the one planner, execution, transactions and stores; no PostgreSQL code or dependency; what is outside the profile is refused with PostgreSQL's own error; embedded as well as served; the surface of the application database; not work of the alpha (.ai/decisions/0007-rrflowdb-postgresql-compatibility.md:18-31).
- ADR-0008: the application database is a store of its own, the context store is not reachable as tables through this surface, and no transaction spans the two. Not built (.ai/decisions/0008-project-context-store-and-application-database.md:24-29).
- The contract fixes PostgreSQL 18 behaviour over protocol 3.0, 14 areas and 137 cells, SCRAM sign-in only, 15 limits, results that are complete or an error, an engine-issued stamp for each statement or transaction, shared typed relational operators, and no PostgreSQL meaning taken from the query library's conversions (docs/reference/protocol/postgresql.md:97-145 and 219-301). Its rows on the codec and the parser (308-309) ask for an evaluation and decide nothing.
- Gate H owns the order: values and catalogue, transactions, lowering, then the wire as a PostgreSQL module of rrd-server (docs/roadmap/rrflow-1.0/gate-h.md:151-160).
- H-08a today: 189 cases, 179 of them recorded from the locked PostgreSQL 18.6; the engine answers none. Five of the seven clients are selected but not locked, none has been run, and they are recorded as not next (docs/roadmap/engine-identity-owner-direction-20261130.md:1451).
- RRFlow authors the profile itself; only the protocol and the SQL it implements enter (AGENTS.md:179-184). The direction record (line 269) reads H-08 the same way and notes that whether 'pgwire' meant the protocol or the library was never said.
- GraphQL is the precedent here: it names a third party's parser in rrflowQL and lowers its tree into the engine's one query, without touching storage (rrflow/ql/src/graphql.rs, graphql/lowering.rs). It works because GraphQL asks for less than that query offers; SQL asks for more.
- rrflowTX today: snapshot isolation, the first committer wins on written keys, no locks, no savepoints, and write skew is allowed (docs/reference/components/rrflowtx.md:45-72).
- What a SQL write can lower to exists since 2026-12-29: rrflowQL's write statements become a whole new record version or a retirement (rrflow/ql/src/mutation.rs:188-247).
- One process holds a store, through an exclusive lock on its manifest, so a program and the daemon cannot open the same store together (rrflow/lsm/src/manifest/open.rs:8-60).
- Records that disagree. (a) Isolation: DEC-9 offers every PostgreSQL level, SERIALIZABLE included; the contract (line 116), H-08c and cases PG1-TRANSACTIONS-019 and 020 refuse it; the direction record (line 118) leaves it to the owner. (b) The contract says the startup database selects an engram (postgresql.md:90); ADR-0008 makes it the application database. (c) The profile refuses CREATE DATABASE, and the harness creates one for every case (lab/compatibility/src/session.rs:331-340), so no case can pass against rrflowDB until the harness has a second way. (d) H-08e wants all seven clients to connect, and the profile refuses what the .NET client sends at connect.
- Seen while placing the first steps, not reported by a lens: the owner's answer of 2026-12-23 gives the later PostgreSQL surface to rrflowDB (.ai/docs/rrflowdb/boundary.md:19), while Gate H and the contract place its transactions in rrd-engine, its language in rrflow-ql and its listener in rrd-server. The plan must say which crate holds the SQL session, and why.

## Where the researchers agree

- The gap left open on 2026-12-25 is closed: pgwire 0.45.0 (2026-12-30) has Close, Flush, portal suspension (stopping a result after a number of rows), cancel keys for protocols 3.0 and 3.2, version negotiation and channel-bound sign-in in its source.
- pgwire is not settled: eight 0.x minor versions in 2026, security fixes on 2026-11-09 and 2026-12-30, and no fuzz targets. No lens compiled it.
- After login its message limit is a constant near 1 GiB against the profile's 16 MiB, so the project must bound frames itself with either codec.
- Among the ways to build the wire, the project's own codec comes out first in all three. The surface is stable: PostgreSQL 19's libpq still requests protocol 3.0 by default.
- The wire is the smaller cost. The larger ones are the session state behind the messages, SQL's meaning, and the catalogue that drivers read.
- A SQL parser written from nothing is not justified now.
- A listener before values, transactions and lowering is a change of order that only the owner can grant. Recording what the seven clients send to the locked reference is not: it is the open part of H-08a.
- ADR-0007's point 4 has no package in H-08. The in-process form needs no listener and can come before it. One process holds a store, so it excludes the daemon on the same store.
- ring is already in rrd-server, so neither an own codec nor the library with its ring feature adds a new native cryptography component.
- Two lenses (fit, primary-sources): today's plan cannot hold SQL in any avenue. It takes one source and at most one join, its conditions are two-valued where SQL needs three-valued logic, and it has no distinct, union, subquery, values or write operators.
- Two lenses (fit, primary-sources): the locked parser's tree keeps quoted names, type lengths and precision, and parameter text, and has no position for an operator. 50 of the recorded errors carry a position, so the missing ones must come from the tokens.
- Two lenses (fit, primary-sources): some pinned clients cannot sign in with an account made today. RRFlow stores at least 600,000 iterations; the Rust client refuses more than 100,000, and so does the Node client by default. The fit lens adds the Java client. Read in tagged source, not run.
- Two lenses (fit, primary-sources): with its default type loading, Npgsql 10.0.3 needs pg_proc, pg_range and pg_enum, which the profile does not list.
- Two lenses (fit, primary-sources): SERIALIZABLE cannot be claimed on rrflowTX as it is, because only written keys are checked at commit.

## Where they differ

- What comes first. Fit ranks the SQL session first; the other two rank the own codec first. They answer different halves: the order of work, and who writes the wire. For the order the fit lens's evidence is stronger, because it rests on this repository's tests, gate and recorded cases, and neither of the others argues against it. The codec keeps first place among the wire choices. So the session is 1 and the codec is 2, to be taken together and built in that order.
- When the in-process form enters. Fit: the session boundary from H-08b, as the surface the cases test. Primary-sources and trend: the open itself after H-08d and before H-08e. Both hold: the boundary grows with H-08b to H-08d, and a supported open for another program follows H-08d, because it also needs an installation rule (rrd/engine/src/engine/installation/open.rs:49-52).
- Whether the surface is tied to the query library. Primary-sources: the parser cannot be upgraded alone without a second copy in the build, because DataFusion 55.0.0 requires 0.62. Fit ran cargo's own resolution over the whole workspace, every feature and target, and found that no build compiles the parser; the lockfile only names it. That measurement is stronger than an inference from dependency metadata. If the verifier confirms it, the main reason for a copied or re-authored parser falls away, and the contract's line 309 needs a correction.
- Which parser version. Fit: staying on 0.62.0 costs nothing. Primary-sources: 0.63.0 and 0.64.0 fix exponential parse time on nested text, so 0.62.0 is a way to stall the server. The dated changelogs weigh more, because this text comes from the network. If the parser is not tied to the query library, a newer version can be taken; the measurement decides.
- The place of the library. Trend ranks it second, on adoption; the others rank it fourth, on what its source does. Behaviour read in source against the contract's limits weighs more than downloads, which include automated builds (one version alone shows 1,853,300).
- A thin client slice. Primary-sources ranks it second, trend third, fit last. For the order, the repository's own records win. For the method of proof, all three agree.
- What clients ask at connect. Fit found no catalogue query in the source of psql or of the Rust, Go, Node and Java clients. Primary-sources says so only for the Java client and declines it for psycopg, pgx, node pg and psql, where it searched one file each. Treat it as unproven until a trace exists.
- How READ COMMITTED would work. Fit: row locks, waits and a recheck of the changed row, because recorded cases 016 and 017 expect a wait that ends in 55P03. Primary-sources: undo and retry of the whole statement, as YugabyteDB does, or REPEATABLE READ alone at first. The recorded cases are stronger on what the profile demands, and retry alone does not answer them. The mechanism belongs to the commit-path decision; narrowing the profile belongs to the owner.
- Copy or write again. Trend: a changed copy of the parser is the common route. Primary-sources: only re-authoring is admissible. The repository's rule decides: AGENTS.md forbids copying a crate tree, so a copy would need the owner's word.
- Figures that differ only by method. Packages the library adds: 6 for the message layer and at most about 20 for the server (fit, by comparing lockfiles), against 19 with ring and 23 with aws-lc-rs (primary-sources, resolved by cargo). Its message layer: 2,391 lines without tests, about 3,900 with them. The resolved count is the better one. No rank depends on these.

## To be measured here

| What | How | What it settles |
|---|---|---|
| How many recorded cases the SQL session answers in process after each package | A new test in rrd/engine/tests reads the profile's cases, calls the session and compares with expected/*.json by the harness's own rule. Report the count out of the 145 required runnable cases after H-08b, H-08c and H-08d, apart from any network result. | Whether the session boundary and H-08's order are right. If the count does not rise with each package, one of them is wrong and a client slice gains. |
| What the locked parser keeps, on three versions | A scratch crate outside the product with sqlparser 0.62.0, 0.63.0 and 0.64.0, default features off, PostgreSQL dialect. Over the 738 statements check every type length, quoted name and parameter and count the tree fields that changed. For the 50 recorded errors with a position, compute the position from the tree and tokens and compare. | Option 2 against options 3 and 6, and which version to lock. A position or modifier that cannot be recovered moves option 3 up. |
| Parse time and stack use on hostile text | Nested keyword chains, parentheses and casts up to 1 MiB of text, and statements nested 64 and 256 levels, on the stack a statement really gets; debug and release, Windows and Linux, with the parser's native stack guard off. Record the worst time and the stack used. | The profile's nesting limit, and whether 0.62.0 may face a network at all. |
| An own codec and the library on the same input | Two time-boxed prototypes outside the product, each given the same wire, sign-in and COPY cases and the same hostile frames: split, oversized, truncated, negative counts, plaintext before TLS, a short cancel request, a declared 1 GiB frame, and one prepared query that returns 1 GiB with no row limit. Count project lines, added packages, adapter lines changed from pgwire 0.43 to 0.45, peak memory and crashes, on Rust 1.99.1. | Option 2 against option 4. The library wins if its adapter is under about half the own codec's lines and enforces 16 MiB frames and protocol 3.0 without replacing its loop. |
| What the seven clients send, when the owner asks for the clients | Lock the five unlocked clients by digest. Run each against the locked 18.6 reference with statement logging and a byte capture: connect, one prepared query, one table description, cancel, return to pool. Keep the traces beside the cases. | Whether pg_proc, pg_range, pg_enum and the .NET client's subquery enter the profile. The traces also become test input for the codec and seeds for its fuzz targets. |
| Sign-in with each client at 4,096, 100,000, 100,001 and 600,000 iterations | Set scram_iterations on the locked reference, create a user at each value, connect with the seven clients, and record success and login time. | Whether PostgreSQL sign-in needs a second stored verifier of at most 100,000 iterations. It changes no rank. |
| Durable commits and writer time for one SQL statement | On a clone of this repository with a release build: one SELECT, one autocommitted INSERT, and BEGIN with three INSERTs and COMMIT. Count log syncs and read the engine's writer waited and held figures, first through today's HTTP operations as the baseline, then through the session. | That SQL transaction state lives in the engine with one durable commit for each transaction, and how finely SQL statements are audited. |
| Which isolation levels hold, and what READ COMMITTED costs | Two-session schedules: the profile's 21 transaction cases and a write-skew schedule. Then, on a clone with a release build, 2, 8 and 32 writers updating overlapping rows, once with statement retry and once with row locks: retries, median and 99th-percentile latency, lost updates, and the single-writer baseline. | The mechanism for READ COMMITTED, shared with the commit-path decision, and whether SERIALIZABLE can be offered honestly if the owner wants it. |

## The claims it rests on

| Claim | Source | Check |
|---|---|---|
| Gate H's packages H-08a to H-08h name none for ADR-0007's point 4 (the same database opens in a process without a server); H-08e requires H-08c and H-08d; and the dependency spine says 'A wire-only server cannot skip those exits.' | docs/roadmap/rrflow-1.0/gate-h.md:151-160 ; .ai/decisions/0007-rrflowdb-postgresql-compatibility.md:23 ; docs/roadmap/rrflow-1.0/executable-dependency-spine.md:248-256 | confirmed |
| One architecture test fixes rrd-server's production dependencies on workspace crates at exactly rrd-contract and rrd-engine, and another forbids rrd-engine eleven transport crates (axum, hyper, rustls, tokio-rustls and others). So parsing, binding and transaction state must sit behind rrd-engine, and the wire module can only frame messages. | rrd/engine/tests/workspace_architecture/dependencies.rs:161-169 ; rrd/engine/tests/workspace_architecture/retired_and_inputs.rs:55-79 | refuted |
| PGlite (PostgreSQL compiled to run inside a program) reported 10,048,112 weekly npm downloads on 2026-06-25, up from 1 million just over a year before. Vendor's own figure. | https://electric.ax/blog/2026/06/25/pglite-reaches-10-million-weekly-downloads | confirmed |
| RisingWave, Materialize and Readyset each keep their own PostgreSQL wire implementation in their repositories and last changed it on 2026-12-23, 2026-12-15 and 2026-12-22. | https://github.com/risingwavelabs/risingwave/commits/main/src/utils/pgwire ; https://github.com/MaterializeInc/materialize/commits/main/src/pgwire ; GitHub commit history of readysettech/readyset, folder psql-srv | confirmed |
| In PostgreSQL 19's documentation (19.0 released 2026-11-19) libpq still requests protocol 3.0 by default, and 3.2 is the only newer version. | https://www.postgresql.org/docs/19/protocol-overview.html (54.1.4) ; https://www.postgresql.org/docs/19/libpq-connect.html | confirmed |
| pgwire published eight 0.x minor versions in 2026 (0.38 to 0.45, the newest on 2026-12-30) and two high-severity security advisories, on 2026-11-09 (GHSA-95f6-gpr7-g65r) and 2026-12-30 (GHSA-8rj9-9hhv-8qxc). | https://crates.io/api/v1/crates/pgwire ; https://github.com/sunng87/pgwire/security/advisories | confirmed |
| In pgwire 0.45.0 the limit on a large message after login is a compiled constant of about 1 GiB, and an extended query run without a row limit collects its whole result in memory before the first row is sent. The profile's default frame limit is 16 MiB. | https://static.crates.io/crates/pgwire/pgwire-0.45.0.crate : src/messages/mod.rs:64-70, src/api/portal.rs:213-256, src/api/query.rs:315 and 394-416 ; eval/compatibility/postgresql-core-1/allowlists/limits.toml:6 | confirmed |
| No build of this workspace compiles sqlparser, although Cargo.lock names 0.62.0 under four DataFusion packages: rrflow-ql enables only recursive_protection on the query library, with its default features off. The lockfile entry alone is not a build, so the check is the cargo command. | cargo tree --offline --locked --workspace --all-features --target all -e all -i sqlparser, run in (the fit lens got no result) ; rrflow/ql/Cargo.toml:34 | confirmed |
| sqlparser 0.62.0's tree keeps an identifier's quote style and position, a varchar's length, a numeric's precision and scale, and a parameter's text such as $1; its binary operator node has no position. | https://github.com/apache/datafusion-sqlparser-rs at v0.62.0: src/ast/mod.rs:246-254 and 979-986, src/ast/data_type.rs:73 and 1017-1024, src/ast/value.rs:207 | confirmed |
| Npgsql 10.0.3's default type loading at connect reads pg_proc, pg_range and pg_enum besides pg_type, pg_class and pg_namespace. The profile's catalogue area lists none of the first three. | https://github.com/npgsql/npgsql/blob/v10.0.3/src/Npgsql/PostgresDatabaseInfo.cs ; eval/compatibility/postgresql-core-1/profile.toml:169-184 | confirmed |

## Not verified

- Nothing was compiled or run against a server. pgwire 0.45.0 was not built on Rust 1.99.1 (it declares 1.89), and none of the seven clients was run.
- That the SQL session's operations will be enough for the listener (describing a statement before it runs, inferred parameter types, row limits) is a design, not a finding.
- The operators SQL needs (scan, values, three-valued filter, project, join, aggregate, sort, limit with offset, append, and one write operator over them) are one lens's derivation from the profile. No outside source was found for how SQL writes map onto valid time and known time.
- That a parser newer than 0.62.0 can be taken without a second compiled copy follows from the cargo result and was not tried. The lockfile would then name two versions.
- That all 50 recorded error positions can be derived from the locked parser was judged by reading, not computed.
- The size of an own codec (low thousands of lines) and of an own SQL grammar (at least that of rrflowQL's) are estimates.
- PGlite's download figure is the vendor's own, and PGlite is PostgreSQL itself compiled to WebAssembly.
- Why RisingWave, Materialize, Readyset and CockroachDB keep their own codecs is inferred from commit history. No account of a move in either direction was found.
- That Turso's rebuild of typing and catalogue in December 2026 shows wire-first work being redone is the researcher's reading; Turso does not say so.
- The sign-in limits were read in source and no sign-in was tried. RRFlow's stored key has the form SCRAM needs, but the two password normalizations were not compared.
- SERIALIZABLE by refusing a commit whose reads were overwritten is one lens's reading, supported by a paper read only as an abstract.
- That an application linking the engine is refused when it opens an installed store was read, not run. The check hashes the path its caller passes.
- The durable commits for each statement today (two for a query, six for an autocommitted write) were counted in code, not timed.
- No lens looked at how fuzz targets run on the pinned stable tool chain, or where they sit in the framework, which names no folder for them.
- Object mappers, migration tools and database consoles were not examined.
- What the first research run concludes about the query library was not available to any lens. If claim K8 holds, neither the codec nor the parser depends on it; the analytical part of lowering does.
- Not checked by the verifier: What the three researchers each reported; statements such as 'all three put the in-process form first' were not compared with their reports.
- Not checked by the verifier: That the parser reads 730 of the 738 statements. I recounted 189 cases and 738 statements, but took the 730 from the project's record of 2026-12-25 and did not run the parser.
- Not checked by the verifier: The count of 42 wire messages. PostgreSQL 18's page lists 52 message formats, and I did not reproduce which ones were left out.
- Not checked by the verifier: The figure of 19 added packages for pgwire's server part. The 6 for the message layer alone I confirmed from its manifest and this lockfile.
- Not checked by the verifier: The size of an own codec or of an adapter that enforces this profile's limits. The line counts given are of other projects' code.
- Not checked by the verifier: Whether an own sign-in with channel binding really needs no new package, for example to read the certificate's hash algorithm.
- Not checked by the verifier: What the seven clients actually send at connect. I read source for Npgsql and tokio-postgres only; no client or server was run.
- Not checked by the verifier: Psycopg 3.3.6's default protocol version, and pg_query and squawk-parser for option 8.
- Not checked by the verifier: pgwire's behaviour when running; everything about it here was read in its source, its advisories and its change log.
