# RRFlow installed lifecycle

**Status:** active target contract; canonical local-engram startup and retry slice implemented, operation and release qualification remain open
**Coordinate:** `rrflow://rrflow-instance/data/reference/deployment/installed-lifecycle`
**Owner:** default-distribution acquisition, project installation, readiness, verification, repair, restore, salvage, and removal semantics
**Reviewed:** 2026-09-15

This record defines the stable target behavior of an installed RRFlow 1.0
engram. The [alpha objective](../../objectives/rrflow-1.0-alpha.md) owns the
measurable result, the [roadmap](../../roadmap/rrflow-1.0.md) owns completion
order, and the [execution portal](../../roadmap/rrflow-1.0-execution-map.md)
routes to the active exact-path record, generated inventory, and linked
evidence. This document cannot mark any of them complete.

## Product boundary

The default release has one operator entry point:

- `rrflow` on Linux and macOS;
- `rrflow.exe` on Windows.

The executable contains or is manifest-bound to every first-party engine,
rrflowKV, rrflowMX, rrflowQL, Arrow/DataFusion, graph, lexical, vector,
TurboQuant, installation, verification, recovery, and default adapter asset
needed after bundle acquisition. Internal Rust crates remain explicit library
boundaries. Optional Kubernetes, mesh, provider, project-database, Connectome,
and host-tool integrations remain adapters and are not required for local
readiness.

The default alpha does not require an operator to discover or launch
`rrd-server`, `rrflow-mcp`, a security bootstrap binary, a supervisor, or a
controller. Their reusable behavior must be linked behind the primary command
or moved to an explicitly selected, manifest-accounted optional artifact.

## Two installations, two meanings

Do not conflate these boundaries:

1. **Distribution acquisition** obtains and verifies the platform archive,
   executable, manifest, checksums, signatures/attestations, SBOM, licences,
   schemas, templates, default profiles, and required runtime/model assets.
   It never creates project state.
2. **Project installation** runs `rrflow install` against an explicit project
   root and creates exactly one engram plus its initial authenticated RRD
   instance. It never downloads a missing prerequisite.

Every installed byte is either immutable distribution content, a previewed
RRFlow-owned project integration, canonical rrflowDB state, or a declared
operator-controlled output such as a credential sink or backup target.

## Canonical command tree

The target command vocabulary is:

```text
rrflow version
rrflow install identity
rrflow install discover --project <root> [--profile <id>]
rrflow install attunement-schema
rrflow install plan   --project <root> --identity <256-bit-hex> --mode fresh|existing --profile <id> [--configuration <toml>] [--attunement-proposal <json>] [--allow-project-source-read]
rrflow install apply  --project <root> --plan <file> --expect <sha256>
rrflow install status --project <root>
rrflow attune status|resume|cancel ...
rrflow serve          --project [<namespace>::<project>=]<root> [--project <namespace>::<project>=<root> ...] [endpoint options] [--stop-poll-interval-ms <ms>]
rrflow stop           --project <root> [--every-project] [--wait-ms <ms>] [--poll-interval-ms <ms>]
rrflow attach propose --project <root> --to <served-root> --as <namespace>::<project> --by <who>
rrflow attach status  --project <root>
rrflow attach approve --project <root> --expect <sha256> [--wait-ms <ms>] [--poll-interval-ms <ms>]
rrflow attach reject  --project <root> --expect <sha256>
rrflow namespace list
rrflow namespace create  <namespace>
rrflow namespace drop    <namespace>
rrflow namespace place   --project <root> --as <namespace>::<project>
rrflow namespace release --project <root>
rrflow instances
rrflow ready          --project <root> [--served-as <namespace>::<project>] [endpoint options]
rrflow verify         --project <root> --level quick|full
rrflow repair plan    --project <root> --output <file>
rrflow repair apply   --project <root> --plan <file> --expect <sha256>
rrflow backup create|list|verify ...
rrflow restore plan|apply ...
rrflow salvage        --project <root> --output <absent-path>
rrflow delete plan    --project <root> [--with-backups]
rrflow delete apply   --project <root> --plan <file> --expect <sha256> --name <whole name>
rrflow uninstall plan --project <root>
rrflow uninstall apply --project <root> --plan <file> --expect <sha256>
rrflow query ...
rrflow context ...
rrflow mcp ...
```

Every command also accepts `--json`, `--instance-registry <dir>` and
`--instance-registry-lock-wait-ms <ms>`, which name this user's
[instance registry](#instance-registry) and how long to wait for its lock.

An error is one `error: <text>` line on stderr with exit code 1. A
`warning: <text>` line on stderr reports something a command could not do
without failing; the only one is a closing `rrflow serve` that could not
update the instance registry, because a closing server has no answer on
stdout to carry it.

Names may change only through the roadmap owner before implementation. The
semantics may not be weakened by aliases. `dev up`, `dev doctor`,
`rrd-server initialize`, and the standalone security initializer have been
removed rather than retained as alternate commands. Existing standalone
backup/recovery controller flows remain implementation inventory, not an
alternate supported lifecycle.

## Installed state and ownership

The project locator is `.rrflow/config.toml`. It contains only bounded,
non-secret coordinates needed to locate and authenticate the installed engram:
format and product identity; project, engram, and instance IDs;
project-relative rrflowDB, token-key, and operator-credential locations; and
the plan, profile, executable, installed-record, and active-configuration
digests. Canonical mutable state never lives in this file. In particular, it
contains no absolute host path, endpoint, plaintext secret, model-provider
setting, or UI preference.

The managed persistent container is `.rrflow/rrd/` in the project's writable
layer. Each install, repaired candidate, or restored candidate has a distinct
root below `.rrflow/rrd/roots/<storage-root-id>/`; the locator selects exactly
one active root and its publication receipt. An active root remains normally
mutable by rrflowKV. Repair and restore never reuse it as their output.
Publication fsyncs the candidate, then durably replaces the single locator
file with a platform-specific atomic file-replacement primitive and fsyncs the
parent where supported. Cross-device or otherwise non-atomic publication
fails before mutation. The engine-persisted installed record owns project,
engram, instance, storage-root, profile, specialization, bundle, schema,
policy, and plan identities. The locator and record must agree before open;
neither is synthesized on startup.

Existing-project integration obeys file ownership at action granularity:

- an absent `AGENTS.md` may be created from a selected bundle template;
- an existing instruction file is changed only through an exact previewed,
  bounded RRFlow-managed inclusion and explicit apply;
- provider-specific files contain forwarding behavior only and cannot copy the
  instruction, lifecycle, product, or memory authority;
- every create/edit records the before digest, after digest, ownership marker,
  permissions, and removal rule; and
- uninstall removes an RRFlow-owned file or managed region only when its
  current digest/marker still matches, otherwise it reports drift and leaves
  project-owned content untouched.

Application databases, generators, harnesses, CI, models, meshes, and clients
are discovered only as inactive candidates. Activation requires a separate
typed binding, exact configuration, permissions, budgets, and authorization.

## Lifecycle state machine

Planning has no installed state: a plan is an immutable external artifact.
The engine-owned project lifecycle is:

```text
ABSENT
  -> APPLYING
  -> INSTALLED
  -> ATTUNING
  -> READY

READY <-> DEGRADED
READY|DEGRADED -> QUIESCED -> READY
APPLYING|ATTUNING|QUIESCED -> RECOVERY_REQUIRED
INSTALLED|DEGRADED|RECOVERY_REQUIRED -> REPAIRING
REPAIRING -> INSTALLED|DEGRADED|QUARANTINED
INSTALLED|READY|DEGRADED|QUIESCED -> REMOVING -> RETAINED
RETAINED -> APPLYING
```

`QUARANTINED` is fail-closed and cannot serve or accept normal mutations.
`RETAINED` has no active service, credential, provider binding, or project-file
integration. Its locator permits only authenticated status, verify, backup,
restore, and an exact reinstallation plan over the retained engram. Because
uninstall is not deletion, it never claims that retained bytes
are `ABSENT`.

Attunement's own seven-state job machine remains nested beneath the installed
engram and does not redefine these states. Events and traces observe committed
state; they never manufacture a transition.

## Read-only nested repository discovery

`rrflow install discover --project <root>` reports present tracked Git submodule
directories as provisional candidates before an installation exists. It uses
the bundled inventory profile, existing bounded root-anchored Git inputs and
source observations. The JSON identifies the profile and Git inputs, states
whether an index was verified, recommends separate projects, and labels its
coverage `present_tracked_gitlink_directories_only`. It never follows a child
Gitfile, creates an engram, or chooses or authorizes an installation. Missing
or untracked nested repositories are outside this result, and source changes
can make it stale. `selection_available: false` explicitly marks the user's
separate/shared setup choice as not implemented. The real-checkout and test
evidence is [recorded here](../../evidence/change-journals/gate-d/nested-gitlink-discovery.md);
full installation remains owned by Gate D.

## Install plan

First obtain one explicit identity input with `rrflow install identity`. It
returns `installation_identity`, generated from the OS entropy source, and
writes no project or engine state. Retain that input across previews of this
installation; obtain a new value for each independent project. The identity
is not a credential and must not be reused to claim that two independent
engrams are one. A UI can allocate it once when beginning installation and
retain it with its pending preview, requiring no extra user entry.

`rrflow install plan` is pure. It may read project metadata and bundle content,
but it does not create a database, generate/read a credential, write a file,
invoke a project command, contact a provider, bind a socket, or activate an
adapter. The plan is canonical serialized data whose SHA-256 covers:

- binary/bundle, template, specialization, attunement-profile, schema, runtime,
  model, and configuration identities;
- stable project/engram/instance identity, fresh/existing mode, and the exact
  project-inventory precondition digest without embedding an absolute host
  path;
- the full effective revisioned configuration, not an opaque or caller-supplied
  digest, plus independent deployment-form, storage-profile, and endpoint-
  presentation coordinates;
- every create, bounded edit, permission/ACL, directory, locator, state,
  principal, role, grant, seat, representation candidate, adapter candidate,
  credential generation/delivery, service, verification, and removal action;
- execution ordering, rollback or resume semantics, resource limits,
  authorization requirements, and expected receipts; and
- files intentionally preserved and capabilities intentionally inactive.

Repeated planning over unchanged inputs is byte-identical. A stale plan fails
before mutation.

Initial source access is off by default. For a new installation that needs the
bootstrap principal to read eligible project source, pass
`--allow-project-source-read` while planning. The preview then includes the
canonical `ProjectSourceRead` action and declares its `instance_prefix` resource
scope; the grant covers the installed instance, not only a later selected file.
The alternative is the unchanged default grant list. Apply accepts only those
two canonical lists and still requires the exact preview digest. This choice
does not enable source or context export, make a path eligible, select a
provider, or change any existing engram. An older executable rejects the new
option as unsupported.

`rrflow install attunement-schema` emits the machine-readable shape of an
attunement proposal without writing project state. An explicit
`--attunement-proposal <json>` may select and order recognized steps, including
repeated kinds, with bounded descriptions and estimates. Descriptions are
metadata bound to the plan; they do not configure Connect or activate another
capability. Estimates are declarations, not measured work or authority to
exceed the engine's configured budgets. The engine checks the
version, bounds and recognized effects; Verify, when selected, must be the final
step. The
schema describes the proposal shape; engine validation also enforces semantic
rules and is authoritative. The selected proposal is included in the versioned
preview, its step descriptions and estimates are bound to the attunement and
installation digests, and apply revalidates the preview before effects rather
than rereading the proposal file. The installed attunement plan retains step
kinds, positions, bounded descriptions, estimates and descriptor digests, and
an authorized plan read returns them. A description is metadata, not
executable configuration; the plan digest binds it, so it cannot change
without changing the plan's identity. A step the engine derives from
evidence carries a description built from that evidence: the step's name,
and the file counts and bound grammars it was selected on. Editing a project
source after preview still requires a fresh plan or authorized replan.

An explicitly proposed Parse step may include a versioned `parse_policy` with
case-sensitive extension/language bindings and work limits. Its values remain
in the selected plan and change its digest; an absent policy remains inactive.
The engine checks policy placement and applicable Inventory and transaction
ceilings when planning and applying installation. The policy is a declaration:
Parse execution and enforcement of its native memory limit are not yet available.

Explicitly selected plans may complete after their final selected Connect or
Inventory checkpoint without an added Verify step. Completion records the
selected effects; it does not assert independent verification or full project
indexing. After a source edit, a completed plan consisting of these supported
effects may produce a newly authorized successor while retaining its predecessor
and receipts. Acceptance observes the source again and rejects a mismatch;
the filesystem observation and engine commit are not an atomic snapshot, so a
concurrent edit after observation is not excluded by this check.

Without a proposal the bundled profile plans only Connect and bounded
Inventory, the two effects that observe the project without changing it. The
profile also declares the capabilities it offers (`available_capabilities`).
After the Inventory checkpoint commits, `attunement-replan-preview` derives the
successor plan from evidence read from the committed inventory records: the
ordered capabilities whose preconditions the evidence satisfies and that the
installed engine can execute. The preview carries that evidence (`evidence`),
and the derived plan equals `derive_attunement_plan` over it, which any client
can recompute; its step digests bind the evidence digest. A capability without
an installed executor is never selected, so a derived plan never reaches
`phase-unavailable`; today the executable set is Connect and Inventory, and each
later executor widens it. An explicit proposal still selects the initial plan by hand
within the profile's offered capabilities; a replan after a committed Inventory
derives from evidence and replaces that selection. This interface does not yet
generate a handoff, invoke a model, or establish indexing completion.

Installation-plan contract version 4 seals the explicit identity input and
`project_root_sha256`, a digest of the initial canonical root. Identical project
content does not allocate an engram identity. New apply and interrupted recovery
must match that root before effects. Once the installed locator and record are
published, relocation, reopen and exact completed replay retain the persisted
identity; the live path is not its permanent identity. Prior version-1/2/3 plans
are rejected. Attunement plans, jobs and commands use their independent version
3, which added the readable step descriptions; version 1 and 2 attunement
state and commands are rejected. Installation results retain version 1. Installation previews now carry an
explicit preview-format version 1 and reject unversioned or unknown preview
formats. Product version remains `1.0.0`. No migration for earlier attunement
state or preview files is provided. An installation is carried to a later
executable by [`rrflow upgrade`](#upgrading-a-project-to-a-later-executable),
which moves no data; a build that lays storage out differently still needs a
migration, and none exists.
`rrflow --json version` advertises `installation_plan_contract_version` so
clients can check the installation boundary without treating the frozen
product version as a capability signal.

The plan also previews `acquire_installation_lease` and the ninth
managed path, `.rrflow-install.lock`. Its precondition means absent or a
validated private, empty, single-link regular file; its removal rule is
`retain_for_exclusion`. File presence does not mean an installation is active
or complete. The native handle lock is the only admission owner. Apply and
recovery retain it through locator publication and intent acknowledgement;
contenders fail immediately with a storage conflict. Closing the handle or
process termination releases ownership without unlinking the file. Lease
contents are never repaired, PID/age never permits takeover, and unrelated
projects have independent admission. Read-only preview creates nothing and
excludes this path from project inventory only after validating it. Invalid
new-install preconditions are checked before creation, then checked again
under the lock. This local native-file contract establishes no network-share
locking qualification.

Version 4 seals the linked generic template bytes and selected specialization
in `InstallationBootstrap`, persisted within the installed binding. `--profile
default` selects a provider-neutral seat; `--profile clyffy` explicitly selects
the bundled Clyffy seat. Both keep endpoint candidates absent and external
process, network invocation and activated-provider lists empty. Installation
never activates a provider or rewrites project-owned instructions.

The thirteen managed paths include the lease, intent, locator staging file,
`.rrflow/bootstrap.md` and its staging file. Ten ordered actions distinguish
credential generation in the intent from later credential delivery. The plan
binds the ten initial logical records (seat schema/record, security policy/audit/
head, configuration, installed binding, checkpoint and pending attunement
plan/job), owner-only directories and secret files, entropy sizes, and the
rrflowKV owner's format coordinates. Initial semantic payloads are bounded to
one MiB each and four MiB together; these are semantic admission limits, not a
claim that physical storage uses exactly that number of bytes. Template and
rendered instruction text are each limited to 64 KiB.

Owned assets pin LF checkout bytes. Preview seals their exact digests; apply
rejects altered or rehashed bundle input before effects. Instructions publish
through an exact-content staging file. Recovery checks its bytes, and installed
inspection/open/replay reject instruction drift without silently repairing it.
Dynamic time and secret inputs are obtained only during authorized apply through
the existing engine clock and OS entropy authority. Actual installed/transaction,
credential and manifest digests remain in existing receipts. The attunement job
remains pending; this bootstrap is not verified source indexing or provider
configuration. The [D-01 accepted matrix](../../roadmap/rrflow-1.0/gate-d-evidence.md#d-01-accepted-installed-foundation-2026-10-21)
binds native qualification and foundation acceptance to exact candidate evidence.

## Install apply

`rrflow install apply` accepts only the named plan and expected digest. It:

1. resolves and revalidates the exact bundle and project preconditions;
2. acquires a nonblocking native lock on the previewed private empty
   `.rrflow-install.lock` file without following an unreviewed link or mount
   change; retains that handle through final acknowledgement;
3. prepares the accepted clock anchor and secrets once in the private intent;
4. creates the private engram directories and publishes exact bundled instructions;
5. creates the plan-addressed rrflowKV root and delivers the prepared credentials;
6. commits the installed binding, initial seat, security authority, checkpoint,
   audit, configuration and pending attunement plan/job through `RrdEngine`;
7. verifies the committed instance and atomically publishes its minimal locator; and
8. acknowledges the exact intent without treating file presence as job completion.

Every crash boundary resumes the same plan or fails closed. It cannot create a
second credential, policy, engram, instance, audit outcome, or project edit.
No listener becomes ready before authentication policy and the installed
binding are committed.

## Project source preconditions

Installation and attunement replanning use a version-three bounded source
precondition. The shipped profile owns safety exclusions and work limits. For
an ordinary Git repository with `.git` inside the admitted project root, the
engine reads bounded local configuration, index, `info/exclude`, and applicable
`.gitignore` inputs. Tracked files remain eligible despite ignore patterns;
safety exclusions still take precedence. Non-Git projects remain supported.
Ignored edits do not invalidate a plan; eligible source or admitted Git-input
changes require a fresh plan. The engine revalidates observed files, directories,
and present/absent Git inputs before returning the precondition.

Symbolic links, directory aliases, mounts, special objects and tracked submodule
roots are non-followed leaves. No target content or nested repository is admitted
by discovering one. Linked-worktree Git files, external ignore files/configuration
includes, sparse/split indexes, unsupported repository extensions, conflicted
entry kinds and non-ordinary Git metadata inputs fail explicitly. Supporting
those arrangements requires additional admission and implementation; the engine
does not consult ambient user/global Git configuration or run Git commands.

This is still a read-only precondition, not a durable source-tree snapshot. It
rereads eligible content, has no metadata-only reuse proof, and does not activate
the Inventory executor. Canonical snapshot/change-set publication, cancellation,
full resource accounting and installed Inventory restart evidence remain D-03 work.

## Current pre-release slice and rollout

Packages `D01-02-canonical-engram-layout-and-configuration-v1`,
`D01-04-precanonical-authority-convergence-and-install-recovery-v5`, and
`D01-05-engine-owned-installation-clock-v1` implement the current concrete
startup slice without claiming the complete target above:

- `rrd-contract` owns `InstalledEngramIdentity`, three independent deployment
  coordinates, and a strict self-digesting format-3 `EngramConfiguration`,
  including `clock.maximum_rollback_ms` with a zero default and required native
  storage limits;
- the bundled default configuration or one explicit regular, non-symlinked
  TOML file up to 64 KiB is read during planning, validated below hard compiled
  maxima, assigned revision 1, and sealed into the plan;
- apply never rereads that mutable input. It consumes the sealed value and
  creates, in declared order, `.rrflow/`, `.rrflow/rrd/`,
  `.rrflow/rrd/roots/`, `.rrflow/credentials/`, bundled bootstrap instructions,
  one create-new storage root, token key, credential document and `.rrflow/config.toml`;
- the active configuration is committed inside rrflowDB at
  `server/state/<instance>/configuration/active` before locator publication;
- locator format 2 projects the sealed storage policy for admission before
  WAL replay. Installed open and read-only inspection validate that projection
  against the installed record and effective configuration before readiness;
- query, live-query, query-index, and context requests above the installed
  ceiling fail before their data operation; and
- server capabilities and generated OpenAPI/SDK types expose the effective
  configuration and exact deployment coordinates. Reasoning ceilings are
  visible, while `governed-reasoning-runner` remains honestly unavailable;
- before the first `.rrflow` directory exists, `RrdEngine` obtains one fallible
  `host_system_time` / `unverified` observation and publishes one owner-only,
  plan-addressed recovery intent containing that frozen anchor and the exact
  generated token/credential bytes. Ordinary callers cannot supply time. Retry
  accepts the intent only when its own
  digest and the plan, target, project precondition, profile, executable, and
  configuration still match;
- apply creates or exactly verifies each declared directory, store, token,
  credential, one semantic installation commit, pending locator, and active
  locator. It classifies empty, committed, published, and complete states and
  removes only the exact pending locator and acknowledged intent it owns;
- deterministic test-only observation covers lease acquisition and ten
  durable stages: intent, directories, bootstrap staging/publication, store,
  token, credential, engine commit, locator publication and intent acknowledgement. Retrying the same plan
  preserves the first clock anchor and leaves one token, credential, installed
  record, policy, audit/checkpoint result, attunement plan/job, and locator;
- recovery, exact replay, and installed open compare a fresh observation with
  the anchor and fail closed when time is unavailable or rollback exceeds the
  sealed policy. Read-only inspection still completes structural checks and
  reports `current`, `rollback_within_tolerance`, `rollback_exceeded`, or
  `unavailable` with exact non-secret coordinates; the last two make overall
  verification fail;
- malformed, symbolic, foreign, mismatched, partly committed, or missing-secret
  recovery state is preserved and rejected rather than guessed or overwritten;
  and
- primary CLI, internal server process, embedded MCP, checked six-language SDK
  conformance daemon, deployment catalogue, and Kubernetes rendering now use
  canonical installation/open. The pre-canonical manifest/private binding,
  raw product CLI, development supervisor, standalone security initializer,
  and server initializer are removed with no successful compatibility reader.

### Reasoning-limit configuration

Installation can seal reasoning ceilings from `install plan --configuration
<toml>`. Copy the complete bundled
[`default-engram-configuration-v3.toml`](../../../rrd/engine/assets/install/default-engram-configuration-v3.toml)
as the input and edit its existing `[reasoning]` table, for example:

```toml
[reasoning]
max_run_elapsed_ms = 120000
max_steps = 16
max_step_elapsed_ms = 15000
```

This is a two-minute, sixteen-step, fifteen-second-per-step configuration
example, not a complete configuration file. The current engine embedding path
uses the fifteen-second step ceiling for waiting and result acceptance. Total
run time and step-count enforcement still require the governed reasoning runner.
The full input must retain its required storage/clock/recall/query sections.
Preview and apply the sealed installation plan through the existing commands;
do not edit an installed `.rrflow/config.toml` to bypass the active revision.
Post-install governed configuration changes remain D-06 work.

The existing parser requires positive limits, per-step time no greater than
total time, and compiled maxima of one hour per run, 10,000 steps and five
minutes per step. The default is fifteen minutes, 256 steps and one minute
per step. `governed-reasoning-runner` is unavailable. A synchronous embedding
adapter may continue after its caller times out; its execution slot remains
occupied until it actually returns. The engine returns a non-retryable deadline
error and does not accept late output. This bounded wait is not proof of
end-to-end loop prevention, cancellation or a provider cost ceiling. The
[LFG/SWAG budget contract](../inference/lfg-swag.md#user-selected-effort-and-run-budgets)
owns aggregate accounting, retries, effort presets, stop/resume and required
runtime proof. Existing query/context limits remain separately enforced.

The Rust embedded generation API additionally accepts a process-local
cancellation handle. FeatureHash observes it cooperatively; other adapters
may finish their current blocking call before releasing admission. This is
not an installed daemon/UI Stop operation or durable cancellation after restart.

### Native storage limits

The required `[storage]` configuration separates active-state, output, cache,
and maintenance controls:
`mutable_accounted_bytes` (128 MiB default), `mutable_versions` (1,048,576),
`projected_output_bytes` (128 MiB), `source_page_bytes` (256 MiB),
`page_cache_bytes` (64 MiB, zero disables
caching), `wal_flush_target_bytes` (64 MiB) and
`memtable_flush_target_versions` (524,288). The first two are native active-state
hard caps; the next three bound retained projected allocations, live owned
source-page allocations and cache residency;
the last two are soft synchronous maintenance targets. A single atomic batch
may exceed a soft target only within hard admission. These are not aggregate
RSS bounds. Protocol ceilings and checked native conversion
reject invalid configuration. Current limits require reopening; no live
configure operation or qualified capacity profile is implied.

Source-page admission precedes file-page allocation and decompression. It
counts the compressed input and decoded output while both exist, and retains
the charge through cache eviction, Arrow clones/slices and reader/database
close. Raw mapped pages remain borrowed and use the separate file-pin policy.
Cache pressure evicts cache owners before returning typed resource exhaustion;
held reader buffers cannot lose their charge. Storage admission diagnostics
expose `retained_source_bytes`, `peak_source_bytes` and
`denied_source_allocations`. These count owned page payload allocations, not
allocator overhead, borrowed mappings, snapshot-input backing bytes or RSS.

Immutable maintenance adds `compaction_input_bytes` (1 GiB),
`compaction_input_logical_bytes` (256 MiB), `compaction_input_versions`
(4,194,304), `compaction_output_segments` (256), `compaction_elapsed_ms`
(30,000) and `compaction_l0_segments` (64). Verified segment metadata admits
compressed and decoded input, including complete hot-key histories, before
cursor decoding. Logical bytes count page payloads, not heap overhead or RSS.
The deadline is cooperative between records/partitions and before publication;
it cannot interrupt a filesystem operation. Output partitions are bounded
before creation. L0 saturation denies further write admission if synchronous
maintenance cannot make room, including repeated attempts after a prior flush.
Explicit flushes also cannot exceed the L0 cap. Pressure never authorizes
pruning protected history. Unpublished partition files from interrupted work
remain subject to the existing validated garbage collector. Total on-disk
history, higher-level debt, retained snapshots and process memory are separate
qualification obligations; these controls do not claim those are bounded.

Flushes partition the mutable table at key boundaries using the native
`CompactionPolicy::target_segment_bytes` output target (8 MiB default), also
used for compaction. This is a logical payload target, not a physical-file or
RSS cap; one complete version chain stays together even when larger. The plan
borrows boundary keys and checks the complete output count against both L0
and output-segment limits before syncing or creating output. Each partition
uses the existing v6 writer; one manifest publishes every partition and the
successor WAL together. Failed partial output remains unreachable and is
reclaimed by the existing collector. The cooperative maintenance deadline
applies before publication. The [partitioned-flush evidence](../../evidence/change-journals/gate-c/c-07d-partitioned-flush.md)
does not establish installed capacity or a completed soak.

A compaction-budget denial at a soft write-triggered flush defers that optional
merge and retains its debt/failure counters. The incoming write still must pass
hard L0, reclamation and mutable admission before WAL append; a failed optional
merge cannot by itself consume otherwise available write capacity. Native I/O,
corruption and publication uncertainty are not ignored. Cleanup ownership begins
before partition creation, including when idle work fails before publication.

Writers also offer one immutable compaction quantum when L0 debt between
flushes reaches a full configured input-segment quantum, or the hard L0 cap
if smaller. Smaller debt remains eligible for idle upkeep. The offer runs
before a flush needs additional slots; if no earlier quantum
was offered, a newly flushed table can trigger one afterward. A write never
loops to drain debt or offers a second compaction at saturation. This path does
not flush the mutable tail as a side effect of housekeeping. The same hard
admission and protected-snapshot rules apply; failed admission is backpressure,
not permission to exceed the cap. The [foreground debt record](../../evidence/change-journals/gate-c/c-07d-foreground-debt-progress.md)
separates this component behavior from installed capacity evidence.

While serving, the existing one-second host sweep offers one engine-owned
physical maintenance quantum to a single joined worker. Busy ticks are skipped.
Each admitted quantum either reclaims a bounded pending inventory or performs
one bounded compaction to reduce L0 debt. It uses the same writer lock and
configured limits and does not flush the active mutable tail or advance logical
cursors. For both foreground commit maintenance and idle upkeep, the store
explicitly permits pruning superseded physical versions:
registered transactions remain protected, read views and named checkpoints
retain their generations, and logical versioned keys remain data. Standalone
automatic maintenance retains all versions for untracked copyable snapshots;
an owner may select the explicit protected-snapshot entry point. Shutdown and
cancellation stop new offers and join any admitted quantum; the cooperative deadline still cannot
interrupt a blocked filesystem call. Embedded hosts can offer the same work
through `RrdEngine::maintain_storage`. The
[idle-maintenance evidence](../../evidence/change-journals/gate-c/c-07d-idle-maintenance.md)
and [owned-history evidence](../../evidence/change-journals/gate-c/c-07d-tracked-history-maintenance.md)
do not replace installed latency, drain or soak qualification.
The [foreground retention evidence](../../evidence/change-journals/gate-c/c-07d-write-history-retention.md)
also checks that enabling diagnostics does not change retained state.

Retained mutable generations share an ownership-based pool per opened database:
`retained_mutable_bytes` (512 MiB), `retained_mutable_versions` (4,194,304) and
`retained_mutable_generations` (64). A writer reserves a complete copy before
copy-on-write and before WAL append; cancellation releases only the owners it
actually drops. Readers can retain their charge after the database closes.
The byte charge covers keys, values and version records, excluding allocator
and tree overhead. Independently reopened pools do not establish a host quota.

The normal write path now invokes bounded reachability reclamation after
publication and on reopen, before appending the incoming batch. Controls are
`reclamation_inventory_entries` (262,144), `reclamation_metadata_bytes` (64 MiB),
`reclamation_delete_files` (1,024), `reclamation_delete_bytes` (1 GiB), and
`reclamation_elapsed_ms` (30,000). Current, captured-reader and checkpoint
manifests protect their files. Complete admitted inventories and protected
references are checked before deletion; damaged references fail closed.
Partial deletion cycles synchronize completed removals and retain pending work.
A partial cycle returns reclamation pressure before the incoming WAL append;
retries drain that finite work before admitting additional growth.
A single file larger than the deletion budget reports explicit pressure.
Elapsed limits are cooperative and cannot interrupt native filesystem calls.
These controls do not qualify actual disk exhaustion or sustained capacity.

Engine transaction serialization uses a FIFO admission gate with
`transaction_admission_requests` (64 active plus queued requests),
`transaction_admission_bytes` (64 MiB aggregate serialized logical request
charge), and `transaction_admission_wait_ms` (30,000). A bounded counting sink
measures each request without allocating a second serialized buffer. The
active owner remains charged until its actual guard drops. Timeout and pending
cancellation release queued reservations; a panic in effect code fences future
admission. These controls cover the existing transaction/unique-index/function/
flight/task/operator gate, not transport parsing or total process allocation.
`AuthorizedInvocation::cancel_pending` controls an authenticated embedded
invocation waiting for that gate; it is not an HTTP disconnect hook or rollback
of effects already admitted. Request-context deadlines are checked before
admission. Native `transaction_admission_snapshot` exposes content-free current
and peak charge; no new wire operation or independent lifecycle is introduced.

Recovery and mutation-free inspection use `recovery_metadata_bytes` (64 MiB),
`recovery_files` (262,144 admitted file reads), `recovery_read_bytes` (1 TiB
conservative whole-file charge), `recovery_wal_bytes` (256 MiB),
`recovery_wal_frames` (1,048,576), and `recovery_elapsed_ms` (120,000). Metadata
is admitted before allocation, immutable files before segment opening, and WAL
size/frames before payload materialization. Inspection charges repeated reads
again, including its full-file digest pass. Its hashing loop checks elapsed
work and rejects changed file lengths. Budget exhaustion preserves bytes and
returns explicit non-readiness; it does not repair tails or relax the installed
policy. Elapsed checks are cooperative, not interruption of an OS call. These
work bounds do not establish recovery disk reserve or total process RSS.

Apply, interrupted installation, reopen, inspection, backup restore and restore
publication lower the same sealed policy into native storage options. A low
replay limit denies access without modifying authoritative bytes; inspection
does not silently retry with larger defaults. Configuration format 2 and locator
format 1 are replaced pre-release shapes and are rejected, not migrated or
silently defaulted. Product version remains 1.0.0.

A new install keeps a leftover `.rrflow` folder exactly where it is (the
owner's 2026-10-31 decision was that such a folder must be adopted in place,
not refused; the relocation into `.rrflow/previous/<plan id>/` that an earlier
implementation chose was never the owner's). The folder and `.rrflow/rrd` are
bound in the plan by native object identity and security descriptor, nothing
inside them is moved, deleted or re-permissioned, and RRFlow creates its own
private `roots` and `credentials` beside the project's entries. A pre-canonical
`instance.toml` stays where it is; only a project with a locator is an
installed engram and is refused.

The tracked development manifest has been deleted because no source path reads
it. The clock substrate proves only relative rollback against a sealed anchor:
it does not authenticate or correct UTC, detect every forward error or drift,
or establish runtime-wide timestamp high-water rules. Platform synchronization
diagnosis, explicitly authorized correction, and native clock qualification
remain open. D-01's bounded native filesystem and ACL qualification is accepted
in the linked matrix. Configuration plan/apply, attunement phase execution, full
verify/repair/restore/uninstall, service integration, release assembly, and
clean-machine qualification remain separate packages. The staged rationale and
exit proofs are in the
[canonical engram/configuration research](../../research/rrflow-canonical-engram-configuration-and-runtime-controls.md#rollout-sequence).

## Native secret leaf-file boundary

Token keys, operator credentials, installation recovery intents and restore
publication intents use one engine-owned bounded reader. It opens once,
validates that handle before and after reading, and rejects multiple hard
links, non-regular objects, oversized content and observed length/mtime drift.
Exclusive creation establishes permissions before writing any secret bytes;
reading never repairs permissions or replaces an unsafe file.

On Unix, the leaf open uses no-follow and nonblocking flags, requires the
effective user's ownership, and denies group/other permission bits. Creation
requests mode `0600`. On Windows, creation supplies a protected DACL granting
only the current process user and LocalSystem. The reader checks the opened
disk object's owner, protected non-null DACL, basic non-inherited allow entries
for those principals, regular/non-reparse attributes and single link. The
read handle excludes concurrent write/delete sharing. Unsupported native
security enforcement fails closed; no runtime ACL utility is required.

These private-object checks compose with retained filesystem authority below.
They do not establish an atomic project snapshot, resistance to every
same-owner race, a credential migration facility, or qualification for arbitrary
filesystems. Privileged foreign-owner cases now pass explicitly on Linux,
macOS and Windows in the
[D-01 accepted matrix](../../roadmap/rrflow-1.0/gate-d-evidence.md#d-01-accepted-installed-foundation-2026-10-21).
The
[native secret boundary journal](../../evidence/change-journals/gate-d/d-01-native-secret-boundary.md)
records real filesystem denial and retained installation/recovery evidence.
D-01's installed foundation is accepted; wider operational and release gates remain open.

## Open, serve, and readiness

### Project map

`rrflow install apply` and every `rrflow serve` regenerate
`.rrflow/project-map.md` (owner decision, 2026-10-31), a plain-language map of
the project for its owner and their AI tools:
- what kind of project it is, from its build manifests;
- its size and main languages;
- the files to start with;
- a folder table.

The map uses the installed profile's inventory policy and the project's Git
ignore rules, so it covers exactly what installation admits, without reading
file contents. It holds no timestamps and is rewritten, through
`.rrflow/.project-map.pending`, only when its content changes. Text between the
`rrflow:notes` markers belongs to the owner and is carried forward unchanged.

The map is a replaceable projection with no authority. A failed refresh is
reported in the command's text output and its trace, and never blocks install
or serve. Install recovery admits both files below `.rrflow`. The map is not
yet a recall record and Connectome does not show it; kernel package K5 owns
making it a projection of the Inventory records.

### Private engram-directory admission

New engine-owned boundaries `.rrflow`, `.rrflow/rrd`, `.rrflow/rrd/roots`
and `.rrflow/credentials` use private native security. Unix creation requests
mode `0700`; admission requires that mode and effective-user ownership on the
opened directory. Windows creation supplies a protected owner/LocalSystem DACL
with object/container inheritance; admission inspects the directory handle's
owner, DACL and non-reparse disk attributes. The default project-parent ACL is
not used as the security policy for these private objects.

For an existing project, a preview instead retains an existing `.rrflow` or
`.rrflow/rrd` as a project-owned ancestor. The approved plan binds its native
object identity and security descriptor (`existing_directory_identity_sha256`,
`existing_directory_security_sha256`, removal rule `retain_existing_directory`);
existing contents and permissions are left in place. The private `roots` and
`credentials` directories must still be new and pass private admission. The
locator and bootstrap are staged in the private credential directory, each with
an identity-bound publication proof, so an identical project-owned file is never
taken for an RRFlow output. A changed ancestor before apply requires a new
preview; ordinary source edits can be replanned. Existing data are not migrated
into the newly created storage root.

Retained-ancestor security snapshots are implemented for Windows (owner, group
and DACL from the opened handle) and Linux (owner, group, mode and POSIX ACLs);
other Unix targets fail closed for this case. Known limits: a changed retained
security descriptor after installation fails closed and has no re-admission
command; an interruption inside a staging or proof write can leave an unproven
file that retry refuses rather than recovers, and the stage-boundary tests do
not prove every possible write window; native filesystem IDs may be reused after
deletion. Linux and macOS behaviour is covered only by the gate.

Apply and recovery validate every present boundary before reading recovery
secrets or advancing store work. Installed locator, credential, open and
inspection operations require all four boundaries. Missing paths are allowed
only during new or interrupted apply. A changed mode, unsupported ACL or
non-directory object is refused without permission repair; project-owned
parents are never tightened. Creation does not replace an existing object.

These checks extend the private-object boundary. A pre-existing private child
or conflicting managed file is refused rather than silently adopted.

### Retained filesystem authority

Installation retains the admitted project directory and each private engram
boundary. Store, manifest, WAL, segment, object, backup, archive and restore
operations carry directory capabilities through their existing owners.
Diagnostic path strings cannot be used as capability inputs. Each relative
component is opened without following links and checked against the admitted
native mount identity. Payload admission rejects nonregular files and multiple
hard links before reads or truncation; this also applies to installation's
project-input inventory. Public standalone path APIs establish authority once
at entry. Host parent aliases may be resolved before initial admission; the
selected root leaf itself cannot be a link.

WAL replay and writable recovery retain the same file. Object digest
verification hands its opened file to vector mapping and snapshot transport;
consumers do not reopen a previously verified pathname. Publication and cleanup
operate relative to retained parents. Locator and vector publication use atomic
no-replace operations, preserving a concurrent winner. Windows publication holds
all ancestors without delete sharing and uses write-through rename. Unix uses
directory-relative rename and directory synchronization. Linux requires native
mount IDs; macOS uses the filesystem identity and mounted-on name; Windows
rejects reparses and volumes without persistent ACL support. Unsupported native
enforcement is an error, with no pathname fallback.

The [containment journal](../../evidence/change-journals/gate-d/d-01-anchored-filesystem.md)
records platform-specific tests and qualification limits. These operations do
not make mutable project content an atomic snapshot or protect against every
same-owner modification. Whole-install exclusivity, bounded installed bootstrap
and the native offline matrix are accepted in D-01.3 through D-01.6. Network
filesystems and arbitrary filesystem implementations are not qualified by the
local native runner results.

### Installed engine admission

Normal open is `open_existing`, never create-or-open. A read-only inspector
first resolves the project locator, validates the installed closure, and
assesses the engine-owned host observation against the installed clock anchor
and policy. Unsupported, corrupt, or unsafe-time state is rejected before the
persistent engine is opened. Accepted open then validates the same locator,
record, anchor, and configuration again while authenticating the CURRENT
manifest closure, replaying only complete contiguous WAL frames, and restoring
the MVCC view. A torn final frame is reported as a
repairable condition; it is not truncated by a read-only open.

`rrflow serve` composes the HTTP, WebSocket, and selected MCP presentation in
the primary process. An optional outward process adapter may supervise it, but
cannot initialize state or define readiness.

`rrflow ready` succeeds only when an authenticated challenge proves the exact
installed project/engram/instance, binary/bundle digest, policy revision,
storage profile, commit/read stamp, and required subsystem status. For alpha,
the readiness proof includes a bounded engine operation and persistence health.
A PID, port, TCP handshake, marker, JSON file, source path, or compile result is
not readiness.

### Served endpoint record

A served engram records where it listens, so that another local process can
find an instance started from the project folder. Connectome and
`rrflow ready` use it. The record is an endpoint candidate under
[H-07](../../roadmap/rrflow-1.0/gate-h.md#h-07-devpulse-managed-cloud-and-homelab-packages),
never readiness.

- **Publication.** After the server binds, `RrdEngine` writes
  `.rrflow/serving.json` in the private engram directory. It holds the record
  format, instance ID, loopback URL, serving process ID and product version,
  and no credential. The engine writes it beside its final name and moves it
  into place without replacing an object it did not remove.
- **A record found at start is stale.** The serving process holds the engram's
  single writer lock, so a record that exists when it publishes was left by a
  process that no longer runs. The engine removes it first.
- **Removal.** A clean shutdown removes the record if it is still the one this
  process wrote. So does every other return of the serving process after
  publication, such as an announcement it could not write. Only a killed
  process leaves the record in place, until the next serve.
- **Resolution.** `rrflow ready --project <root>` without `--address` reads the
  record and runs the same authenticated challenge against its URL. A missing
  record, an unreachable URL, or a server that cannot prove the installed
  instance and credential is not ready. The record is never trusted on its own.
  The challenge sends the installed credential, so a record that names a
  non-loopback address, another instance, an unknown field or a non-regular
  object is refused before any connection.
- **A second serve.** While another process holds the engram open,
  `rrflow serve` fails before binding. It says the engram is already open and
  names the recorded URL when one exists.
- **The locator is unchanged.** `.rrflow/config.toml` still contains no
  endpoint.

### Stop request

A served engine ends in one of two ways: the operator interrupts it (Ctrl+C), or
`rrflow stop --project <root>` asks it to stop. Both run the same clean
shutdown: the server drains, the engine closes, and the serving record is
withdrawn. When the process serves several projects, the request stops the one
it names and the process goes on with the others; it ends with the last one, or
with `--every-project`. There is one stop mechanism. `rrflow serve` and the internal
`rrd-server` that the [local process driver](local-process-driver.md) starts
both serve through `rrd_server::serve_published`, and the driver stops a
managed instance with the same request `rrflow stop` makes.

- **Authorization.** A stop request is a file in the project's `.rrflow`
  directory. The principals who may stop an instance are therefore exactly
  those who may write that directory. No credential is sent and no network
  operation is involved. Someone who cannot write `.rrflow` cannot stop the
  instance, and a request reaches only a process serving that project.
  - A `.rrflow` directory that RRFlow created is private to its owner, so only
    that user, and an administrator of the host, can stop the instance.
  - A `.rrflow` directory the project already owned is
    [retained as it is](#retained-filesystem-authority) and never made
    private. Its existing permissions then decide who may stop the instance,
    and that may be wider than the user who serves it. The serving process
    does not check who wrote a request.
- **Request.** `rrflow stop` reads the serving record and writes
  `.rrflow/stop-request.json` beside its final name, then moves it into place.
  The request holds its format, the instance ID, and the URL and process ID
  from the serving record, `every_project` when the whole process is to end, and
  no credential. Naming the record keeps a request
  left for a process that has gone from stopping the next one: a serving
  process removes any request it finds when it publishes its record, and it
  ignores a request that names another record. A `stop-request.json` or
  `.stop-request.pending` that is not a regular file of at most 4 KiB is
  refused by name when `serve` starts, and never replaced.
- **Notice.** The repository has no filesystem-notification dependency, so the
  serving process looks for the request on an interval. The default is 200 ms
  (`DEFAULT_STOP_POLL_INTERVAL_MS` in `rrd-engine`), and
  `--stop-poll-interval-ms <ms>` on `rrflow serve` and on `rrd-server`
  overrides it.
- **Completion.** After the engine has closed, the serving process withdraws
  its serving record and then removes the request. The withdrawn record is what
  tells a requester that the shutdown has finished. The request file is not:
  every requester of one record shares it. A request is never taken back, so
  one requester giving up never ends or undoes another's stop. It stays until
  its server has read it, and the next server to serve the engram discards a
  request left for the one before it.
- **Looking again.** The serving process removes these files while requesters
  read them, and a file that is being removed can refuse to be opened for a
  moment. A look that fails is repeated at the next interval, and only a
  failure that is still there when the wait ends is an error.
- **Waiting.** `rrflow stop` waits up to `--wait-ms` (default 60 000 ms,
  `DEFAULT_STOP_WAIT_MS`) and reads the project's serving record every
  `--poll-interval-ms` (default 200 ms). It answers with JSON under `--json`:
  `status`, `project_root`, `instance_id`, `url`, `process_id`, `waited_ms`,
  `wait_limit_ms`, and for `replaced` also `replaced_by_url` and
  `replaced_by_process_id`.

| `status` | Meaning | Exit code |
|---|---|---|
| `stopped` | The serving record is withdrawn: the process that published it closed its engine. This includes a server that was interrupted just as the stop was asked. | 0 |
| `not_serving` | No serving record was published, so nothing was asked to stop. | 0 |
| `replaced` | The process that was asked no longer holds the engram, but another one has published a serving record since. The project is being served; the new server was not asked to stop. | 1 |
| `timed_out` | The addressed record was still published at the limit. The request stays in place: a live server stops when it reads it. | 1 |

A killed server leaves its serving record behind and can never withdraw it, so
stopping it times out. `rrflow ready --project <root>` proves whether a
recorded process is live.

`rrd-server` publishes a serving record only for a plain loopback HTTP
listener, the one endpoint a local client can prove with the installed
credential. With mutual TLS or a non-loopback bind it publishes none, says so
on stderr, and ends only on an interrupt.

### Instance registry

A project's `.rrflow` directory describes one instance, but nothing in a
project says which other projects hold one. The instance registry is this
user's list of the projects they installed or served, so that a client such as
Connectome can find them.

- **A candidate list, not authority.** An entry holds its format, the instance
  ID, the canonical project root, the product version, and whether a serving
  record was published when the entry was last written. It holds no credential,
  no secret and no endpoint. Proof that an instance is live remains the
  authenticated readiness challenge.
- **Location.** The first of these that is set:
  1. `--instance-registry <dir>`, resolved against the working directory like
     any path argument;
  2. the `RRFLOW_INSTANCE_REGISTRY` environment variable, which must name an
     absolute directory. A relative value is refused, because it would name a
     different registry in every folder a command runs in;
  3. this user's state directory:
     `%LOCALAPPDATA%\rrflow\instances` on Windows,
     `~/Library/Application Support/rrflow/instances` on macOS, and
     `$XDG_STATE_HOME/rrflow/instances` or `~/.local/state/rrflow/instances`
     elsewhere. A relative base is ignored. When none of these names a
     directory there is no registry, and the command says to name one.
- **Writes.** `rrflow install apply` records the instance. `rrflow serve` and
  `rrd-server` record it again when they publish a serving record and after
  they close it. Each entry is one private file named for its instance ID and
  the SHA-256 of its project root, `<instance-id>.<sha256>.json`, so no writer
  rewrites another entry. A writer holds the directory's retained `.lock`
  file, writes the entry beside its final name and moves it into place, so
  several engines writing at once never leave a partial or mixed entry.
  Whether a serving record is published is read from the project once the
  writer holds the lock, so a writer that waited writes what is true then.
  RRFlow creates the directory private. A directory that already exists is
  used as it is.
- **Two folders, one identity.** A copied project folder keeps its original's
  instance ID. Both folders keep an entry. The writer is told
  (`other_project_roots` in the registry outcome, and a second
  `instance registry:` line), and the listing reports each as a problem naming
  the other.
- **Bounded waiting.** A writer or lister waits for the lock for at most the
  lock wait: `--instance-registry-lock-wait-ms <ms>`, else the
  `RRFLOW_INSTANCE_REGISTRY_LOCK_WAIT_MS` environment variable, else 5 000 ms
  (`DEFAULT_INSTANCE_REGISTRY_LOCK_WAIT_MS` in `rrd-engine`). Zero means one
  attempt. No retry interval exists: a held lock is awaited once, with that
  bound. A writer that does not get the lock reports the registry as busy. A
  lister reads the entries without the lock and says so.
- **Never a reason to fail or to wait.** The registry has no authority, so
  install and serve succeed when it is missing, unreadable, unwritable or
  locked, and say why it was not updated: in the `instance registry:` line of
  their text output, and in the `instance_registry` member of each project in
  the `serve` announcement and of the `install apply --json` answer (`status`,
  `registry_root`, `reason`, `other_project_roots`). That answer is the
  engine's installation result with this one member beside it;
  `result_sha256` binds the result's own members. A closing `serve` updates
  the registry only after its serving record is closed, so the registry never
  delays what a stop is waiting for, and reports a failure as a `warning:`
  line on stderr.
- **Listing.** `rrflow instances` reads the registry and then each registered
  project. It changes nothing, and it creates no file. For every entry it
  reports the entry itself plus `project_present`, `locator_present`,
  `serving_record_present`, the recorded `endpoint` and `process_id` when a
  usable serving record exists, and `problems` in plain words. It prints no
  credential. An entry whose project folder no longer exists is listed with
  `project_present: false`. A registry file that is not a usable entry is
  listed under `unreadable` with the reason. Neither is dropped. A registry
  nothing has written yet lists no instances. A registry this user can only
  read, or one whose lock is held or absent, is still listed;
  `read_without_lock` then gives the reason. A registry directory that cannot
  be read at all is an error with exit code 1.
- **Namespaces.** The registry directory also holds one private file,
  `.namespaces.json`: the namespaces the operator created and the project kept
  in each. `rrflow namespace` reads and changes it under the registry's lock,
  so whoever may write that directory administers the namespaces, with no
  credential and nothing over the network. A namespace exists, with or without
  projects, because it was created. `rrflow serve` with a name and
  `rrflow attach approve` refuse a namespace that does not exist, and keep the
  project under the name they serve it as. A name is one project's. A project
  is not moved or released while its serving record is published, and a
  namespace that holds a project is not dropped. Dropping and releasing touch
  no project file, and a project whose folder is gone can still be released by
  its path. Unlike the entries this file is authority: when it cannot be read,
  every operation on it fails and nothing is written over it. The internal
  `rrd-server` executable does not read it.
- **Not yet covered.** Only [deleting a project](#deleting-a-project) removes
  an entry. `rrflow uninstall` ([D-11](../../roadmap/rrflow-1.0/gate-d.md))
  owns removing it when the data stays. An instance the local process driver starts is
  registered only when its deployment names a registry, because the driver
  starts it with an empty environment
  ([POAM-088](../../poam/rrflow-1.0-alpha/poam-088.md)).

## Verification levels

Verification has a dedicated read-only inspection API and never calls a path
that creates directories, lock files, databases, checkpoints, projections, or
repairs. The alpha `verify` command acquires an offline inspection lease after
the serving process has stopped. Live health is the separate authenticated
`ready` operation; it cannot substitute for byte-stable verification.

`quick` verifies:

- locator syntax, containment, permissions, and installed-record identity;
- distribution/binary/configuration/schema/profile identities;
- CURRENT pointer, manifest chain head, reachable file inventory, sizes, and
  authenticated checksums;
- WAL header plus contiguous complete-frame prefix without truncation;
- security authority, install/attunement state, audit head, and last commit;
- engine clock source/trust, sealed anchor, current observation or failure,
  rollback, and configured tolerance;
- projection source cursor/generation identities; and
- no active conflicting writer for an offline-only check.

`full` additionally scans all reachable segment pages and value/object payloads,
checks ordered key/version and MVCC invariants, verifies semantic record/link
and unique-index invariants, compares graph directions, verifies BM25/vector
source cursors and artifacts, checks backup catalogues, and executes bounded
exact-oracle samples for approximate projections. Its report records bytes,
pages, records, indexes, elapsed work, limits, omissions, and the exact stamp.

Built since 2027-01-01: `full` does what `quick` does, and counts every record
and relation table of the project again from all its versions. It compares the
count, the times and the bytes with what commits keep about the table, and each
row's current copy with its newest version. The report lists the number of
tables counted and, for each that differs, the kept and the counted rows, how
many copies differ and the first of them; the command then fails. It opens the
store as serving it does, so an interrupted write is recovered first, and it
reads the whole history. The other checks of `full` named above are not built.

## Recovery, repair, restore, and salvage

These operations are deliberately distinct:

| Operation | Mutates installed target | Authority | Permitted result |
|---|---:|---|---|
| Startup recovery | No repair; valid WAL replay only | normal engine open | exact acknowledged state or fail closed |
| Verify | No | read-only inspector | digest-bound report |
| Repair plan | No | engine coordinator over physical/semantic inspectors | digest-bound proposed actions |
| Repair apply | Publication only; never edits the live root in place | `RrdEngine` maintenance coordinator with exclusive lease | verified replacement candidate plus atomic publication receipt |
| Restore | Creates absent target | digest-verified backup plus engine installer | verified replacement candidate |
| Salvage | Writes separate output only | best-effort reader | explicitly incomplete, non-authoritative export |

The first repair classes are:

1. truncate only an incomplete final WAL frame after proving the valid prefix;
2. remove only temporary/orphan physical objects proven unreachable from every
   authenticated current manifest, snapshot, and checkpoint;
3. rebuild graph, scalar, BM25, vector, TurboQuant, and analytical projections
   from canonical committed semantic state and exact source cursors;
4. resume or reconcile install/attunement actions from durable checkpoints and
   exact effect receipts; and
5. restore a digest-verified backup into an absent staging target, verify it,
   then require an explicit publication plan.

Every `repair apply` is offline. It first preserves an authenticated,
content-addressed pre-repair snapshot and then materializes an absent candidate
at `.rrflow/rrd/roots/<candidate-storage-root-id>/` through a filesystem
reflink/clone or fully accounted copy. The plan declares the selected
mechanism, worst-case allocated bytes, fallback, same-filesystem publication
precondition, and locator replacement action before mutation. Repair changes
only the candidate, rechecks the input report/plan digest, records before/after
inventories and an audit receipt in the candidate, and runs full verification
before atomically publishing it through the locator. The prior root remains
retained or quarantined under the exact plan; it is never overwritten.
Acknowledged complete-frame corruption, an unauthenticated manifest choice,
irreconcilable semantic divergence, or unknown authorization truth can never
be "fixed" by guessed values.

### Implemented incomplete-tail candidate repair

The current `repair plan --project <root>` command emits JSON to stdout;
`repair apply --project <root> --plan <file> --expect <sha256>` accepts that
exact artifact. Only an incomplete final WAL frame qualifies. Planning and
ordinary verification preserve bytes; complete checksum corruption, missing
authoritative files, a stale physical inventory or an insufficient recovery
budget deny repair.

The bounded copy includes every regular file in the active root, including
object payloads and the private token. Its plan declares source inventory,
copy bytes, no fallback, same-filesystem publication and quarantine. Only the
candidate WAL is truncated. The original root is retained under a
content-addressed quarantine; a private intent resumes interrupted copy and
publication, and the existing control journal records completion. The candidate
carries before/after inventory identities. This implementation retains the
existing installed root name and locator binding, matching the current restore
publication profile. General locator replacement, other repair classes and
full semantic/index verification remain D-11 work. The
[C-07f journal](../../evidence/change-journals/gate-c/c-07f-native-capacity.md)
separates implementation and compilation from native qualification results.

## Backup and restore

Backup creation is an authenticated engine operation at one snapshot boundary.
The application-complete form includes logical semantic commits, catalogues,
immutable objects, the engram's control state, configuration/schema
identities, projection source coordinates, and the receipts needed to prove
completeness. Backup verification is read-only and verifies the digests of the
whole catalogue closure. A digest detects changed bytes; it does not
authenticate a producer, because the catalogue shares the engram's filesystem
trust domain and a keyed authenticator would sit beside the key it protects.
Verification creates nothing: object stores and restored roots are opened as
existing, and a catalogue file that is absent while retained artifacts exist
beside it is reported as a loss rather than read as an empty catalogue.

A backup carries the index catalogue and not the indexes. A restore builds
them again from the restored records before it reports success: a page of
records to a transaction, with its place kept, so a project of any size fits
and an interrupted restore goes on. The catalogue, its revision and the
control journal are the backup's own. On a clone of this repository (128,961
commits) a restore took 168 s, most of it this.

The control state travels as a content-addressed control-journal archive
(`control-archives/<sha256>.rrd-control-archive`, format `RRDCJA01`), not as
materialized values: readers such as the security audit chain derive state from
the control journal's actions and order, so a restore replays the same
transitions in the same order. The engine declares the families it carries,
and the archive records them:

| Family | Content |
|---|---|
| `server/state/install` | installed record and install checkpoint |
| `server/state/<instance>/configuration` | active engram configuration |
| `server/state/<instance>/security` | security policy (principals, roles, bindings, issuers; credentials as digests) |
| `server/state/<instance>/audit`, `server/state/<instance>/audit-head` | the hash-chained audit records and their durable head |
| `server/state/<instance>/attunement` | attunement plan and job state |
| `server/state/engram` | engram documents |

Every value in these families is non-secret. The token key (`RRD.TOKEN`) and
the operator credential are files outside the store and are never part of a
backup; a restored root has no token key until publication supplies one. Not
carried: session leases, subscriptions, backup and restore operation receipts,
and engram-recovery receipts, which are transient or belong to the instance
that performed the operation. The two catalogue families travel in the
catalogue manifest. A backup whose scope would overlap the catalogue families,
or whose families overlap each other, is refused before any artifact is
written.

The backup catalogue is format version 2. Version 1 catalogues, whose
application-complete entries omitted the control state, are refused rather
than read as complete: `application_complete` is true only when the logical
archive, object payloads, catalogue manifest, and control-journal archive are
all present and digest-verified. The public `InstanceBackupSnapshot` projects
the control state as its own coverage dimension, `installed_control`, beside
`claims`, `catalogues`, and `object_payloads`, so a client reads what a backup
carries rather than inferring it from `application_complete`.

Restore replays the archive after the catalogue and object payloads, one
control transition per archived entry, each committed in the same physical
transaction as a replay-progress marker in the restored root's system space.
An interrupted replay resumes after its last committed entry; a target whose
control state does not hold an entry's recorded before-state fails closed
before any further mutation. The marker stays in the root as restore
provenance, and restore verification checks that the restored journal carries
every archived entry contiguously and in order with the same key, before-state,
value, time, actor, action, and request identities.

On an installed engram the backup catalogue lives at
`.rrflow/rrd/backups/<instance-id>/` and restore staging roots at
`.rrflow/rrd/restores/<instance-id>/<restore-id>/`, both inside the managed
persistent container beside `roots/` and never below it: `roots/` holds only
storage roots the locator can select, and install recovery rejects any other
entry there. Both directories are created on first use, not by installation,
and uninstall retains them with the rrflowDB data. A component or test root
opened outside an installation keeps its sibling `rrd-service/<instance>` tree;
that tree is not an installed-engram location.

Restore never overlays the live data root. It writes an absent staging root,
validates format and application identity before replay, restores canonical
semantic state, validates every object, rebuilds or authenticates projections,
opens it through the same installed engine path, and emits a publication plan.
Publication requires the operator to choose the retained/quarantined old root
and accept the exact digest.

Publication is offline and takes the plan/apply shape of installation.
`rrflow restore plan --restore <id> --backup <sha256>` emits a deterministic,
digest-bound plan that binds the staged candidate, the active storage root it
replaces, the backup that produced the candidate, and read-only evidence of
both roots (physical digest, runtime manifest, runtime cursor, claim sequence,
control sequence); the candidate's installed record must equal the active
record and its configuration must match the locator, and the plan refuses a
served engram because the read-only inspector cannot take its shared lock under
a running writer. `rrflow restore apply --plan <file> --expect <sha256>`
executes only that plan: it holds an exclusive publication lease for the
instance, re-verifies both roots and the candidate's backup closure, carries the
token key into the candidate (a backup never contains it), renames the active
root to `.rrflow/rrd/restores/<instance-id>/<restore-id>.quarantined-<storage-root-id>/`,
renames the candidate into the storage root's own name, opens the result
through `open_installed`, records the publication receipt in its control
journal, and passes quick verification. Because the candidate takes the
storage root's own name, the locator, the installed record, and the single-root
install-recovery rule are unchanged; the quarantined root is never overwritten.
Every stage is durable in a private intent beside the candidate, so a rerun
after a crash at any stage completes the same publication once, and a rerun
after completion returns the recorded receipt as a replay. A candidate whose
configuration revision differs from the active locator is refused; locator
replacement for that case is D-11 work.

## Uninstall and data destruction

Uninstall uses plan/apply and owns only RRFlow-installed integration. It
retains rrflowDB data and backups, stops RRFlow-owned services through
authenticated receipts, revokes active bindings, removes only unchanged
managed files/regions, and durably marks the engram `RETAINED`. The bounded
retention locator remains so status, verification, backup/restore, or an exact
reinstallation can find the bytes without treating them as active. Project
source, application databases, provider state, mesh state, generator output,
and harness state are never deleted.

Deleting data is never an uninstall default. It is a command of its own, under
the contract below. `rrflow uninstall` is not built.

### Deleting a project

`rrflow delete` ends a project for good: its data, its keys and what RRFlow
wrote about it. It is the one lifecycle step that cannot be taken back.

| Rule | What holds |
|---|---|
| Target | The project's locator names its one active root, its instance and its credential. The plan names each path of those that is there, with its files and bytes, and nothing outside `.rrflow` but an interrupted installation's own intent file. A folder without a locator is refused. |
| Retention | What a person wrote stays: notes in the project map, instructions that are not byte for byte what RRFlow wrote, and everything in `.rrflow` that RRFlow does not know. Each is named in the plan with the reason. A `.rrflow` that was there before RRFlow stays, and so does the empty installation lease. |
| Backups | Their files stay, and the plan says so, unless `--with-backups` is given. No command restores them into another project yet: see Recovery. |
| Hold | RRFlow has no record that forbids deleting a project. What holds one back is a process that has its database open: both the plan and the deletion are refused until it is stopped. |
| Authorization | The operator's filesystem, as for `rrflow namespace`: whoever may write the project's private folder. Applying needs the plan's digest and the project's whole name typed: the `NAMESPACE::PROJECT` it is kept under, or its folder's name. No operation does it over the network. |
| Change | The plan is bound to the path, length, time and identity of every file it names. A project that was used since has another, and the old plan is refused. |
| Recovery | None. A kept backup is not one yet: a backup is found under the identity of the project it was made from, a new installation in the folder has another, and `rrflow restore apply` requires the active project's own installed record. [POAM-098](../../poam/rrflow-1.0-alpha/poam-098.md) keeps that gap. A deletion that was interrupted is finished, not undone: the plan is kept in `.rrflow/deletion.json` and the locator is taken aside before the first byte goes, so the project cannot be opened half deleted. `rrflow delete plan` then gives back the same plan, and applying it goes on. |

A damaged database does not prevent it: the plan is made from the locator and
the files. The instructions RRFlow wrote cannot be proven without the database,
so they stay then. Afterwards the project leaves its namespace and the instance
registry; the folder can hold a new project.

## Trace, resource, and debugging evidence

Each lifecycle operation records one correlated trace rooted at the public
request. Required attributes are typed identities/digests and bounded counters,
not secret values or arbitrary paths. Install/repair spans identify plan and
action digests, state transitions, effect receipt identities, fsync/publication
boundaries, elapsed time, and bytes created/read/copied. Verify records every
check class and omission. Serve/readiness records the binary/bundle identity
and authenticated instance coordinates. Restore records source backup,
staging, verification, and publication receipts.

Clock traces contain the lifecycle boundary, source/trust, assessment, anchor,
observation, rollback, tolerance, and failure class. They do not contain
credentials, project content, prompts, private model reasoning, or arbitrary
paths. `SystemTime` supplies fallible wall observations; monotonic process time
is reserved for elapsed waits and measurements and is never persisted as civil
authority.

Failures must identify the exact stage, immutable input identity, safe retry
classification, remaining state, and next permitted operation. Logs and error
details are bounded and redacted.

## Artifact acceptance matrix

The default distribution is not qualified until all rows pass for every
supported target:

| Proof | Linux | Windows | macOS |
|---|---|---|---|
| Native archive and primary executable | `rrflow` | `rrflow.exe` | `rrflow` |
| Archive/executable SHA-256 and manifest inventory | required | required | required |
| Platform signature/attestation and SBOM provenance | required | Authenticode plus required provenance | required |
| Clean machine has no compiler, checkout, sibling repo, registry, or network | required | required | required |
| `version`, install plan/apply, serve, authenticated ready | required | required | required |
| Commit, query/context, close, reopen, verify | required | required | required |
| Crash/torn-tail report, repair plan/apply, full verify | required | required | required |
| Backup verify, restore to absent root, readback | required | required | required |
| Uninstall plan/apply preserves project and retained data | required | required | required |

## Current-to-target disposition

- `rrflow-cli` is now the primary executable for version, deterministic install
  plan/apply, foreground serve, authenticated ready, and quick verification;
  it remains a thin adapter over lifecycle operations owned by `RrdEngine`.
- The new portable locator and engine-owned active configuration are the only
  accepted product destination. The pre-canonical manifest/private binding,
  raw-root startup openers, and creation callers are removed; explicit
  create-or-open engine construction remains only in component tests that do
  not claim installation.
- Installation, retry, replay, open, and quick verification now share one
  engine-owned clock boundary. The native lifecycle combines abrupt termination,
  authenticated restart and backup publication/readback, with graceful SIGINT
  on subsequent Unix shutdowns. The [integration repair receipt](../../evidence/change-journals/repository/interrupted-local-integration-repair.md)
  records local Windows results and binds candidate CI; broader native platform
  and signed distribution qualification remain open.
- The internal `rrd-server` process and embedded `rrflow-mcp` mode require an
  installed project plus the exact distribution executable and call
  `RrdEngine::open_installed`; neither can initialize absent state. They remain
  internal/adapter artifacts rather than additional operator lifecycle roots.
- `RrflowKvStore` has explicit `create_new` and `open_existing` constructors
  beside the retained create-or-open `open`. Every restore path, including the
  local engram authority's, checks a restored target with `open_existing`, so
  an empty or foreign target fails closed; `open` remains for component roots
  and tests that do not claim installation. Inspection is separate and
  read-only.
- `rrflow-cli::dev::supervisor`, its private files, the standalone security
  initializer, `rrd-server initialize`, and create-on-start product paths are
  absent after the D-01 replacement tests passed.
- the engram controller's backup, prune, and restore paths resolve a managed
  instance as the installed project `instances/<instance>` under the engram
  state root: they read its locator, require the controller's
  `--distribution-executable` to be the installed distribution, and act on the
  instance's own `.rrflow/rrd/backups/<id>` catalogue and
  `.rrflow/rrd/restores/<id>/` staging roots — the catalogue the served engine
  lists, and the staging roots `restore plan|apply` publishes from.
  The backup driver opens the instance through `open_installed` with its real
  token key; a project that is not an installed engram, a pre-canonical
  `.rrflow/rrd` component store, or a different distribution is refused
  permanently without creating anything. The former `<state-root>/backups` and
  `<state-root>/restores` lane is gone. A retention decision applies only when
  the engram's recovery points are exactly the instance's catalogue; a
  catalogue that also holds backups created through the served engine's
  `backup-create` is refused until the engram can register them (open D-11
  work).
- the engine's `backup-create`, `backup-list`, and `restore-create` operations
  on an installed engram (opened through `open_installed` by `serve`) write to
  `.rrflow/rrd/backups/<instance-id>/` and `.rrflow/rrd/restores/<instance-id>/`.
  Before that correction they wrote below `roots/`, where install recovery
  rejects any entry but the storage root. Restore stages; publication is the
  offline `restore plan|apply` described above. A restore into an already
  staged target is recovered by opening it as an existing store and verifying
  it, never by creating a database there.
- a backup of an installed engram carries the installed control state as the
  control-journal archive above, and `rrflow restore plan|apply` publishes a
  staged restore into the storage root's own name with the previous root
  quarantined, so a restored engram opens through `open_installed` and reaches
  authenticated readiness ([POAM-031](../../poam/rrflow-1.0-alpha/poam-031.md),
  closed). Still D-11 work: locator replacement for a candidate whose
  configuration revision differs from the active locator, and the remaining
  restore and salvage items under POAM-025.
- current WAL torn-tail repair is retained only as a physical primitive invoked
  by an exact engine repair plan.

## Alpha acceptance

The lifecycle is accepted only when the same release candidate executes the
matrix above on empty and existing projects, with no manual source-tree command
or hidden companion service. That proves an operable product spine; it does not
by itself complete native graph/BM25/vector, streamed DataFusion, reasoning,
attunement, automation, Connectome, or the full RRFlow 1.0 objective.

## Upgrading a project to a later executable

An installation accepts one executable: the one that installed it. After
RRFlow is updated, `rrflow upgrade` binds a stopped project to the executable
that runs the command. Its data, its credential and everything it holds stay as
they are.

```text
rrflow upgrade plan  --project <path>                       > upgrade.json
rrflow upgrade apply --project <path> --plan upgrade.json --expect <plan_sha256>
```

- **The plan changes nothing.** It names the executable and install profile
  the project accepts now and the ones it would accept, by digest.
- **Applying needs the plan's digest**, is refused while a process has the
  project or one of its [workers' stores](#workers-with-stores-of-their-own) open, and is refused when the project changed since the plan.
- **No data moves.** The upgrade is refused unless this executable initialises
  storage and bootstraps a project exactly as the installing one did. A build
  that does not needs a migration, which does not exist.
- **What is written.** One binding, in the store under
  `server/state/install/executable-binding` with its place in the control
  journal, and a copy at `.rrflow/binding.json` for a repair or a restore that
  runs without opening the store. The installation's plan, locator and
  credential are not rewritten. Each binding names the one it replaced.
- **Interrupted.** Applying the same plan again finishes it.
- **After it**, a build that knows bindings refuses the executable the project
  left. A build from before 2026-12-20 knows nothing of bindings and still
  opens a project it installed: keep it off a project that was upgraded.

Seen on a clone of this repository on 2026-12-20: installed and indexed by one
build (1,595 files, with recorded host sessions), refused by the next, upgraded,
and served by it with the same files, sessions and prompt flight.

## Workers with stores of their own

Every writer of one store waits for the one before it. A worker that has a
store of its own waits for nobody: it writes there, in a process of its own,
and what it wrote is folded into the project afterwards.

```text
rrflow worker create --project <path> --name <name>
rrflow worker serve  --project <path> --name <name> --bind 127.0.0.1:<port>
rrflow worker list   --project <path>
rrflow worker fold plan  --project <path> --name <name>      > fold.json
rrflow worker fold apply --project <path> --name <name> --plan fold.json --expect <plan_sha256>
rrflow worker stop   --project <path> --name <name>
rrflow worker remove --project <path> --name <name> [--discard]
```

- **What a worker's store is.** A whole copy of the stopped project's store,
  file by file, at `.rrflow/rrd/restores/<instance>/worker-<name>`: the same
  installation, credential, schema, history and indexes. It records the
  commit it started from, and takes the disk space the project's store does.
  A name is lowercase letters, digits and `-`.
- **Serving one.** `worker serve` opens it by the same checks as the project's
  own store and serves the whole public API on the address given, until it is
  interrupted. The project may be served at the same time on its own address.
  A worker's server publishes no serving record and is not in the instance
  registry: a client is given its address, and uses the project's instance id
  and credential.
- **What a worker's store does not do.** It does not learn the project's
  files, keep cold history, or take or restore backups. Those stay the
  project's; two stores that both learned the same files would have written
  the same records.
- **Folding.** With the worker and the project both stopped, the plan says how
  many of the worker's commits would be brought in, and changes nothing. They
  are admitted after everything the project wrote meanwhile, in the order the
  worker wrote them.
- **When both wrote the same thing.** The plan is refused, naming the worker's
  commit, and nothing is folded: not that commit and not the others. Nothing
  merges two versions of one record.
- **Again.** A worker that goes on writing after a fold folds only what is
  new. An interrupted fold is finished by planning and applying again.
- **Not carried by a fold:** stored objects, claims appended outside a commit,
  and control state such as the worker's own sessions.
- **Measured** on a clone of this repository (1,595 files, 127,721 commits,
  a 357 MB store) on 2026-12-21: a worker's store made in 4.1 s; the project
  and two workers written at once by three processes, 200 commits each, at
  39.5 to 39.8 commits a second each (119 in all), against 29.0 each (87 in
  all) for three writers into the one store; both folds admitted all 200
  commits; the project then held all 1,400 notes.
- **A worker does not catch up.** It reads its own copy; what the project and
  other workers wrote since its store was made is not there.
- **Removing one.** `worker remove` deletes a stopped worker's store. It is
  refused while the store holds what the project does not, or while the
  project runs and cannot say, unless `--discard` is given.
- **Upgrading.** `rrflow upgrade apply` binds every worker's store with the
  project, and is refused while one of them runs.
- **Stopping a worker's server.** `worker stop` leaves a request beside the
  worker's store; the process that serves it finds it within a fifth of a
  second, shuts down as an interrupt would, and the command waits until the
  store is released. An interrupt does the same.
