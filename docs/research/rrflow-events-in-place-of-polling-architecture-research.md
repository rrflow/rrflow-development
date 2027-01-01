# Events in place of polling: architecture research

**Status:** active research; it ranks ways to build and decides nothing
**Coordinate:** `rrflow://rrflow-instance/data/research/events-in-place-of-polling`
**Owner:** research on one question, 2027-01-01; a decision is the owner's and is held by a decision record
**Method:** researched independently from 3 sides (fit, primary-sources, trend), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](../../.ai/workflows/research/README.md))

## Question

For each place that now looks again on a timer, which event replaces the look, in which process does it arrive, and what is a subscriber guaranteed when events are lost, late or repeated? Already decided: the commit log is the engine's one event source, live queries become impact evaluation (H-03), a file notice is only a hint, and sessions do not poll. The avenues serve different events, so rank them by what each removes for what it costs, and say which should not be built.

## In brief

First, let each commit wake its readers. The saved position in the commit log (the cursor) already guarantees that nothing is missed; only the wake is absent. Waiting readers now look again every 25 ms; idle subscriptions, by the code, write an audit entry at each look.

Next, let the operating system name changed files, as a hint only. Before that, build a re-read of just the named paths, or each notice still costs a full look. The records also put the engine's event type (I-01) before any watcher. Keep one rare full comparison: at start, after lost notices, and at a set interval. No system studied dropped it.

Then add one rrflow command that waits and ends with what changed, which wakes an AI session. Keep one GitHub reader while work is in flight, and share its answer with the hooks.

Do not build a webhook receiver (a program GitHub calls), nor rely on the AI client's preview channels or beta events.

Nothing was measured here. Measure idle cost first: it could swap the first two.

## What the check changed

12 confirmed, 2 refuted; the ranking holds.

The order holds: all ten claims were confirmed and both refuted statements are in the ranking's own text. Five amendments are needed. (1) Add the serving process's 200 ms look for stop and attach requests. It is the one always-running poll that no avenue covers, so without it the question's 'each place' is not answered and 'idle is free' is not met even after ranks 1 to 3. It needs its own event, such as a request over the engine's existing local connection or a notice on the one registration folder, or it must be a named exception. (2) Rank 1 must not promise an idle subscription with no writes. It removes the audit write at each look, but the client heartbeat still causes audited writes and a lease renewal for each subscription about every 5 s. The 100 ms socket tick also carries the stopped-project check, so that check needs its own wake. (3) Rank 2 must say that current records block it until Gate I exists. Either the owner accepts I-01 as enough and the record is corrected, or it waits. Until then the work that can start is rank 1, the full comparison part of rank 3, and rank 5. Rank 2 should also plan for the inotify watch limit on Linux and for submodules. (4) Rank 6 covers 18 files, not 20. (5) Rank 4's later route, MCP Events, has more conditions than listed: account plan, Code Mode off, a model that supports auto mode, and certain permission modes excluded. That strengthens the choice of a waiting command first.

Corrected statements:

- Eighteen files under connectome/src set a timed refetchInterval, three of them under devkit/. Frame.tsx only sets refetchIntervalInBackground: false for the whole app, and platform/visibility.ts only mentions the option in a comment and defines a visible-interval helper.
- The list (heartbeat, lease expiry, one-second storage sweep, cold history) is incomplete. The serving process also looks for a stop request and for a project to attach every 200 ms by default, for as long as it runs. Each open socket also wakes every 100 ms. Neither is about time, and no avenue replaces the first.

## Options, ranked

The order and its reasons are as they were before the check; read them with the section above.

### 1. A commit wakes its readers; the durable cursor stays the guarantee

Replaces the 25 ms waits of the change feed and the HTTP live query, and the interval look of each socket subscription. It arrives inside the serving engine process; readers elsewhere get it over the existing socket. A lost, late or repeated wake is harmless because the reader resumes from its acknowledged cursor, which is already built and tested. All three lenses put it first: the guarantee exists, no dependency is needed, it does not wait for I-01, and every later avenue that wakes someone stands on it. By the code it also stops an audit write at every look of an idle subscription. Limit: it saves idle work only. Until H-03 (impact evaluation) each wake still runs a live query at two cursors, so wakes must merge into 'the head is now N'. Timers that are about time stay and must be named: heartbeat, lease expiry, the one-second storage sweep, cold-history maintenance.

**Where it is heading.** Rising, strongest evidence of the set. PostgreSQL 19 (2026-11-19) wakes only listeners of the channel; before, most were woken (commit of 2026-01-15). DBOS went from 2.9K to 60K stream writes per second by batching the signal outside the writing path (2026-07-24). Kubernetes promoted snapshot-then-stream lists to general availability (newsletter of 2026-12-13; its version number is disputed). The one public move away, Recall.ai after three outages on 19-22 March 2025, left a lock taken at commit, not the idea of waking. So the signal must be raised after the commit is durable and the writer is released.

**First step here.** Write two failing tests in rrd/engine/src/engine/tests/subscription.rs: an idle subscription left open adds no audit entry, and a commit made between 'register' and 'wait' is still delivered at once. Then add one process-wide 'runtime head is now N' signal (standard Mutex and Condvar, newest value only) beside the storage port in rrflow/kv/src/engine.rs. Raise it after transaction.commit returns Ok at the three sites that publish a runtime cursor: rrflow/kv/src/repository/runtime/commits.rs:90 and :184, and fold.rs:94. Check separately the cluster path that plans through rrflow/kv/src/hot/commit.rs:81. Replace the sleeps at rrd/engine/src/engine/changefeed.rs:93 and query.rs:286, then the tick at rrd/server/src/http/websocket/session.rs:178, which also notices that a project stopped being served and so needs a stop signal and a lease deadline. Correct the words 'polls' in rrd/contract/src/operation_reference.rs:252 and docs/reference/protocol/subscriptions.md:121.

**Proof.** Serve a clone with the installed release build, with one change-feed reader, one live query and one socket open. Read the engine's measurements, leave it an hour, read them again: page reads, query runs and audit entries have not grown. Change one record: it arrives at once, with the commit-to-delivery time shown. Kill and restart the engine during writes: the received cursors equal the log, with no gap and no repeated effect.

### 2. Operating-system notices name the changed paths, in the serving engine's own follower, as a hint

Replaces the walk of the whole admitted tree at each follower interval (2 s a look, release build, 2026-12-17). It arrives on the follower thread the serving engine already runs for each project. Overflow, sleep or downtime falls back to a full comparison, and a first look after start already starts from nothing. It ranks second because its worth depends on a part that does not exist: an inventory of only the named paths. With a notice but no such inventory, every save still costs a full look. It does not remove the second walk made while the writer is held; the records let a notice request a check, not excuse one. Do not put a second watcher in the editor extension or in a program a hook starts: it would duplicate events and die with its host.

**Where it is heading.** Rising from a high base. Git gained a built-in Linux monitor in 2.55 (2026-06-29), on inotify. The Rust crate notify shipped 9.0.0 on 2026-11-21 and 9.0.1 on 2026-12-19, and made lost Windows details an explicit rescan event only from 2026-08-30. Failures are on the overflow path: Codex drops notify's rescan signal (issue of 2026-11-19, open). No lens found a large tool that left notices for polling, or one that dropped its full comparison.

**First step here.** Build the changed-path inventory first, without a watcher. Beside rrd/engine/src/engine/installation/inventory/selected.rs, whose validate_selected_inventory_path already judges one path, take the last committed inventory plus a set of paths and produce the successor proposal; the test compares it with a full walk of the same tree after edits, a rename, a deletion and a changed ignore file. Drive it by the existing explicit refresh, which docs/reference/agent-bootstrap.md:278 allows before Gate I. At the same time run a small notice recorder under lab/ on this repository during a build. Next land a narrow I-01 (docs/roadmap/rrflow-1.0/gate-i.md:13). Only then let the channel at rrd/server/src/http/server.rs:472, which today carries only 'stop', also carry 'look now at these paths'.

**Proof.** Serve a clone, save one file in an editor, and watch the application name that file as the cause, with one file inventoried and parsed and its new symbol found within the stated time. Run a full build in the clone at the same time: overflows are counted on screen, and a full comparison afterwards finds nothing the notices missed.

### 3. One rare full comparison kept on purpose, built with the first two and not as a separate mechanism

This is what restores certainty when an event is lost: at start, after overflow or reconnect, after sleep, and at a long interval the operator sets. Every difference it finds that no signal named is reported as a fault, so it cannot hide a broken signal. It is the one remaining periodic look at the project and must be named with its cost. Ranked separately because without it ranks 1 and 2 would break the requirement that stale data is never shown as current. It meets 'idle is free' only if its interval is longer than the test hour or it is the named exception.

**Where it is heading.** Steady: rarer and more explicit, not disappearing. DBOS keeps a low-frequency poll for signals lost in a crash (2026-07-24). Windows documentation tells the caller to enumerate after overflow (2025-07-01). The Linux manual advises consistency checks (man-pages 6.20, 2026-09-11). GitHub recommends a scheduled script for failed deliveries (read 2027-01-01).

**First step here.** In rrd/engine/src/engine/attunement/follow.rs, extend FollowTick (line 57) with why the look was made (start, notice, overflow, interval), what it cost, and the paths it found that no notice had named. Keep the sealed interval of the follow policy as the setting for this comparison; today it allows 1 second to 1 hour, so widening it is a contract change to make in the same package.

**Proof.** Serve a clone, switch notices off in settings, edit a file, and wait for the interval: the application shows the comparison, its cost, and the missed path marked as a fault. Switch notices on again and repeat: it finds nothing.

### 4. An AI session is woken by one waiting rrflow command that ends with what changed

Replaces sessions looking again at a job, another agent or a changed record. A command waits on a durable subscription and its exit wakes the session, which is the mechanism this repository already relies on for landing work. A session under way learns of a change through the answer to a tool hook. The engine keeps the cursor of what each session has seen, since a hook may hold no state (ADR-0004). It ranks after commit-wake because without it the polling only moves into the engine. Not built: channels (preview, unacknowledged, and unusable on the protocol revision rrflow-mcp speaks), and the file-change hook, which cannot reach the model. The protocol's Events extension is the likely later route: its cursor, event identity and gap notice match ours, but it is beta on both sides and was not tried here. Every wake is a model turn, so wakes must be merged and filtered to what the session relies on.

**Where it is heading.** Rising fastest and least settled. Channels 2026-03-19; the Monitor tool 2026-04-09; the protocol dropped resource subscriptions and stream replay on 2026-07-28; the Events extension was proposed on 2026-10-05, merged on 2026-11-19 and last edited on 2026-12-11, still marked beta; Claude Code accepts its events as a beta from v2.1.345 (2026-12-10). OpenAI announced webhook delivery only (2026-09-29), so the two clients share no mode a local stdio server can use. The command that exits is the steady part.

**First step here.** After commit-wake, add one subject file under rrflow/cli/src/installed/ for a command that opens or resumes a durable subscription from a given cursor, blocks, prints identifiers and the new cursor, and exits. Two facts shape it: a subscription belongs to the exact session that opened it (rrd/engine/src/engine/subscription.rs:179), and rrflow/cli/src/installed/host_event.rs closes its session after every call. Then let that stub pass on context for the after-tool event: line 191 allows it only for a prompt and a session start today.

**Proof.** Session A starts the command in the background and stops. Session B finishes a job. A wakes with that job's identifier and nothing else, and A's usage record shows no model call in between. Repeat with the engine killed and restarted during the wait: nothing is missed or repeated.

### 5. One local reader of GitHub while work is in flight, its answer shared with the hooks

Replaces the separate reads at every prompt, at session start and at every stop with one reader and one dated result; a reader also skips unchanged answers with conditional requests, which GitHub does not count against the primary limit. It costs no model tokens, needs no public address and can be done now, independent of the engine. It remains a periodic look and must be named: at least six GitHub calls a minute, only while something is in flight, because no supported event reaches this machine. All three lenses recommend this over a receiver. It ranks below client-wake because it lowers a cost and removes no model turns.

**Where it is heading.** Steady. GitHub's guidance to prefer webhooks and to use conditional requests is unchanged (read 2027-01-01). Its general event feed is no substitute: 30 seconds to 6 hours late by its own page.

**First step here.** In scripts/dev/landing_watch.py write the result of look(), with its time, into the mark file at line 185, which today holds only a process id and a time. Let the prompt and session modes of scripts/dev/alarm_gate.py use it while it is younger than a stated age and say that age; keep the gate mode reading GitHub itself, so a push is still refused when alarms cannot be read. Then test whether the needed facts can be read through an interface that returns an ETag. Section 6 of the client session plan later moves this into the engine, so keep it small.

**Proof.** Run scripts/dev/landing_watch.py wait with a pull request open and send several prompts: the count of GitHub calls stays at the watcher's own, and the prompt hook shows the age of what it reports. Stop the watcher: the result ages out and the hook says so.

### 6. Connectome refreshes from the change stream where the data is a committed record

Twenty files under connectome/src set a timed refetch, so a visible window re-runs reads while nothing changes, which breaks 'idle is free'. The seam exists: connectome/src/project/live/use-live-changes.ts resumes by cursor and is used by two views. It is late in the order because it depends on commit-wake, only one lens examined it, and which of the twenty show data a commit announces is not established. Process memory, CPU and storage counters are not commits and keep a timer, only while visible.

**Where it is heading.** Direction outside this repository was not researched. Inside it the move has begun: two views follow the stream (Connectome of 2026-12-29).

**First step here.** After commit-wake, in Connectome's own pull request, list the twenty files by whether what they show advances the runtime cursor. By the code read the audit trail does not, since audit entries are control entries. Mount useLiveChanges once in connectome/src/project/Layout.tsx, and turn the first committed-record view from a timer into an invalidation.

**Proof.** Leave the window visible on an idle project for ten minutes: the calls view in Connectome shows no repeated reads for the converted views. Change a record: the view updates.

### 7. AI clients name the file they edited in the event they already send

The after-tool call already reaches the engine but carries only the tool's name and outcome. One bounded path field would give the changed-path inventory its first producer with no platform code and no overflow. It can never replace rank 2: edits by shell commands, Git and other editors are not reported. Useful only if the recorder at rank 2 shows that notices are unreliable, or as an early proof of the inventory. It waits for I-01 like a watcher, and a path is project content, so it follows the operator's recording setting.

**Where it is heading.** Not researched by any lens.

**First step here.** When the changed-path inventory exists, add one optional, length-limited, root-relative path to HostEvent::ToolUsed in rrd/contract/src/host_event.rs and fill it in rrflow/cli/src/installed/host_event.rs:41.

**Proof.** With file notices off, an edit made by the AI client appears in the application within the stated time, and the same edit made by a shell command does not appear until the full comparison.

### 8. A local receiver for GitHub webhooks: do not build now

All three lenses advise against it. GitHub's only documented way to a local machine is for testing, serves one person per repository and is unsupported for live use; the other relay read says the same of itself. Failed deliveries are not sent again by themselves and the advised cure is a scheduled look, so the comparison stays. It adds an address, a secret, signature checks and a third party for two repositories and one developer, and saves no model tokens. Against this verdict stands GitHub's own advice to prefer webhooks.

**Where it is heading.** Steady. The forwarder's last release was 2025-10-21, and an open report of 2026-09-01 says its socket closes about every five minutes and it then exits; a fix of 2026-12-13 was unmerged. What would reopen it: a hosted RRFlow instance that can take webhooks and serve them over the existing subscription socket, or GitHub offering the protocol's Events over push.

**First step here.** Build nothing. In docs/operations/ci.md, under 'The landing watch on a developer's machine', name this look with its cost, why no event can replace it today, and the two conditions that reopen the question. If it is built later, its events enter through I-01 and I-04, with the delivery identifier as the event identity.

**Proof.** The record names the look, its calls for each landed pull request and its delay, taken from a counted run of rank 5.

## Settled already in this repository

- Order and guarantee: the runtime commit cursor is the only delivery order. Durable acknowledgement, generation fencing, lease, bounded in-flight window and replay after restart are implemented and tested. The same record lists commit-triggered wake-up as not established (docs/reference/protocol/subscriptions.md:121 and :188).
- H-03 owns the convergence of changes/follow and live-query polling with commit-impact delivery, so commit-wake is its first half and not a new roadmap item (docs/roadmap/rrflow-1.0/gate-h.md:15; subscriptions.md:132-134).
- A file notice is an untrusted scheduling hint. Overflow, drop or rescan forces a fresh inventory comparison, and correctness never depends on a rename notice (docs/architecture/engine-data-flow.md:1316-1327).
- A watcher comes after Gate I defines engine events, and its notices enter as authenticated events. Before then, explicit refresh runs the same inventory operation directly (docs/reference/agent-bootstrap.md:275-279). I-01, I-02 and I-04 are open (gate-i.md).
- One event acted on twice: I-01 already requires a producer and event identity, the same result for a repeat, and a conflict when a repeated identity carries different content.
- Host events go from client to engine as one call. Context can come back only at session start and on a prompt (rrflow/cli/src/installed/host_event.rs:191).
- The repository's landing watcher already waits without model tokens and wakes the session by exiting (docs/operations/ci.md, landing watch section).
- Recorded figures, opened in docs/poam/rrflow-1.0-alpha/poam-105.md: 2 s for a look at the project (release, 2026-12-17, line 28) and 941 s to learn an edit made during a reading (debug, 2026-12-25, line 202). The 19.9 s writer hold was read by the fit lens, not by me.
- A runner on the owner's machine may not be connected while the repository is public, so a last step of continuous integration cannot signal locally (docs/operations/ci.md:985-996, fit lens).

## Where the researchers agree

- All three rank commit-wake first and os-file-notices second, and all three advise against a webhook receiver now.
- A wake is only a hint. The guarantee is the cursor for commits and a full comparison for files. A reader must register, then read the head, then wait.
- The signal is raised only after the commit is durable and visible, carries nothing but the newest cursor, and merges with earlier ones.
- A wake alone does not make live queries cheap. Until H-03 each wake runs the query at two cursors, so wakes need merging, an early return when the head has not moved, or a filter on what the commit touched.
- File notices do not remove the comparison: both operating systems document loss on overflow, and nothing reports changes made while the program was down.
- An inventory of only the named paths must exist, or a notice still triggers the full look.
- On Windows a watch on the whole root also receives build output. Watch the admitted top-level folders separately and count overflows. On Linux one watch for each of about 502 folders is well below the usual limit of 8192.
- The file watcher belongs in the serving engine's follower. While the engine is down nothing watches, and a full comparison at start restores certainty. The editor extension and hooks may only submit an event.
- The steady way to wake an idle session is a background command that exits. Channels should not be used. Event text sent to a model must be identifiers and states, never text written by others.
- The remaining GitHub look should be made cheaper and read once for all its users.

## Where they differ

- What an idle socket costs. Two lenses took each socket to look every 100 ms. The fit lens read further, and I confirmed it in the code: the socket ticks at 100 ms, but a subscription is looked at only at its own interval (subscriptions.rs:27-36; the desktop client asks for 500 ms), and an idle one returns before running its query (subscription.rs:264). The fit lens alone found that each such look appends an audit entry when security is on (session/authorization.rs:125, invocation.rs:584). The code supports it; no run has counted it. The double query run at idle is in the HTTP live-query wait only.
- How many places must signal. The fit lens named two commit functions. I found a third that publishes a runtime cursor, fold.rs:94, and a cluster path that plans through hot/commit.rs:81. The primary-sources lens's rule, that every write path must signal, is the right one.
- Whether a watcher may start before I-01. Fit offers amending the two records as an alternative; primary-sources prefers a narrow I-01 first. The records are explicit and the order is given as decided, so I-01 first is stronger. It costs no time: the changed-path inventory can be built and used through explicit refresh meanwhile.
- The protocol's Events extension. Fit says not yet, primary-sources says design for it, trend says add it as a second step behind a setting. The latter two opened the specification and its match with our cursor is good evidence for the shape. The fit lens's client conditions are also confirmed by both: beta, terminal sessions only, and a stop after 20 responses. So shape the waiting command's output to fit it, and decide after the measurement of tokens per wake.
- Whether a notice can replace the second walk made while the writer is held. Primary-sources suggests walking before the writer is taken and rechecking only named paths behind a barrier, and says this guarantees less. The record permits fewer reads only when freshness can be justified. The walk stays until a test shows no missed change.
- Library or direct system calls. Primary-sources and trend point to the corner cases that notify fixed recently; fit notes that a direct binding adds no dependency. Both are feasible on paper, and neither was tried. Git uses a 512 KiB Windows buffer where notify uses 64 KiB, so the overflow count decides.
- The 941 s figure. Two lenses treat it as a figure the watcher could beat. The record says its cause was not looked into (poam-105.md:215), and the edit came while a reading was under way. follow.rs:176-210 steps a job to its end without asking whether files changed, so a check between steps may help more than a watcher.
- The rare full comparison is an avenue of its own for the trend lens and a part of file notices for the others. It is ranked separately here but built inside ranks 1 and 2.
- Two corrections from the code. rrflow/kv/src/writer.rs is the claim batch writer, not the log writer, so it shows the waiting pattern and not where the signal goes. The second-mind programme's line that no Connectome view uses the live stream is out of date: EngineTab and RecordsTab use it.

## To be measured here

| What | How | What it settles |
|---|---|---|
| Idle cost of today's waits | Installed release build serving a clone, security on, nothing changing for an hour, with one change-feed reader, one live query, and 0, 1 and 8 idle socket subscriptions. Read page reads, query runs, audit entries, bytes written and CPU time before and after. | Whether commit-wake or the file look removes more. If idle reads, writes and CPU are negligible, rank 2 goes before rank 1. |
| Commit-to-delivery time, and waits that ended by timeout although data existed | Record commit and delivery time for each cursor at 1, 10 and 100 subscribers, at rest and during a project load, with a kill and restart; compare the received cursors with the log. Also compare commit time with and without waiting subscribers. | A single missed wake means a write path does not signal. A rise in commit time means the signal is raised in the wrong place, or that H-03's filter must land in the same package. |
| One look at the project, split into walk, Git inputs and hashing | Time project_change_fingerprint with nothing changed, on a clone with a populated target folder, release build, Windows and Linux, x86-64 and AArch64. | If it costs tens of milliseconds, a longer interval plus edit hints may be enough and the watcher drops below client-wake. |
| Overflows and missed changes | A recorder under lab/ during a full build, a branch switch and hours of editing: once on the whole root, once on each admitted top-level folder, with 64 KiB and 512 KiB buffers on Windows. Compare with a full comparison after each step. | Library or direct binding, how long the full comparison's interval may be, and whether notices are worth building on Windows. |
| Save to current records, and the writer hold | Run scripts/dev/real_project/app_run.mjs with --edit on a release build, at rest and during the first reading. Record notice, inventory, commit and the second walk separately in the writer's holder measurement. Repeat with the follower checking for changes between steps. | What the 941 s and 19.9 s consist of, and whether the step check or the publication work should come before the watcher. |
| Model turns and tokens per wait, by route, and wakes that led to no action | For the same awaited result, several runs each: a command that exits, a hook that wakes, the Monitor tool, and MCP events. Counts only: fresh input, cache read, cache write, output. | Whether events may replace the exiting command, and whether wakes need a dependency filter before they are on by default. |
| Round trip of 'anything changed since my cursor' from the hook stub | Median and 99th percentile including process start, on Windows and Linux. | Whether a running session can be checked at every tool call, or only before tools that write. |
| GitHub calls and wake delay for each landed pull request | Count calls and 304 answers, and the time from a check finishing to the session waking, with today's loop and with one shared reader. | Whether a delay of up to a minute matters enough to reopen outside-push. |

## The claims it rests on

| Claim | Source | Check |
|---|---|---|
| PostgreSQL 19, released 2026-11-19, changed NOTIFY to wake only backends listening to the notified channel; previously most backends were woken. | https://www.postgresql.org/docs/19/release-19.html | confirmed |
| DBOS keeps its table as the source of truth and uses the notification only to ping readers. Batching it outside the writing path raised stream writes from 2.9K to 60K per second on one server, and a low-frequency poll stays for signals lost in a crash (2026-07-24). | https://dbos.dev/blog/postgres-listen-notify-scalability | confirmed |
| The change feed and the HTTP live-query wait sleep up to 25 ms and look again. The live-query look has no early return when the head equals the caller's cursor, so at a non-zero cursor it runs the same query twice each time. The subscription record says delivery is checked on a bounded polling cadence and not awakened by each commit. | rrd/engine/src/engine/changefeed.rs:83-98; rrd/engine/src/engine/query.rs:258-291; rrflow/ql/src/live.rs:89-118; docs/reference/protocol/subscriptions.md:121 | confirmed |
| Each look of an idle socket subscription authorizes under a newly generated request identity, and that authorization appends an audit entry when security is enforced. The desktop client asks for a look every 500 ms. | rrd/server/src/http/websocket/subscriptions.rs:27-54; rrd/engine/src/engine/subscription.rs:230-268; rrd/engine/src/engine/session/authorization.rs:125; rrd/engine/src/engine/invocation.rs:584-632; connectome/src-tauri/src/rrd/client/live.rs:44 | confirmed |
| When the Windows directory-change buffer overflows, its whole content is discarded and zero bytes are returned; the caller should then enumerate the directory or subtree. | https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesexw | confirmed |
| Git 2.55 (2026-06-29) added Linux support to its built-in file-system monitor. It uses inotify and not fanotify, because fanotify needs elevated privileges, and needs one watch for each directory. | https://about.gitlab.com/blog/whats-new-in-git-2-55-0/ | confirmed |
| This repository's records allow file notices to request an inventory pass only after Gate I exists and as authenticated engine events; before then explicit refresh invokes the same inventory operation directly. | docs/reference/agent-bootstrap.md:275-279; docs/architecture/engine-data-flow.md:1320-1325 | confirmed |
| The MCP Events extension provides cursors, an event identity for removing repeats and a 'truncated' sign for a gap, with push over stdio, but its specification is still published as beta. Claude Code accepts such events from v2.1.345 as a public beta behind an environment variable, in interactive local terminal sessions only, and stops after 20 responses without a user message. | https://raw.githubusercontent.com/modelcontextprotocol/ext-events/main/specification/beta/events/events.mdx; https://code.claude.com/docs/en/mcp | confirmed |
| GitHub's command-line webhook forwarding is only for testing and development, is not supported for live webhooks, and allows one person at a time per repository. Separately, GitHub does not redeliver failed deliveries automatically. | https://docs.github.com/en/webhooks/testing-and-troubleshooting-webhooks/using-the-github-cli-to-forward-webhooks-for-testing; https://docs.github.com/en/webhooks/using-webhooks/handling-failed-webhook-deliveries | confirmed |
| An authorized conditional request to GitHub's REST interface that is answered 304 does not count against the primary rate limit. | https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api | confirmed |

## Not verified

- No cost was measured in this run. The gain of every avenue for this project is unproven.
- Audit growth of about 7,200 entries an hour for each idle subscription at 500 ms is arithmetic from the code, as is the figure of up to 80 query runs a second for a waiting live query.
- Whether the cluster, restore and index paths publish a runtime cursor outside the three commit sites named.
- Whether another process can commit to the same store, which an in-process signal would not reach.
- Whether the exact features enabled for windows-sys expose the directory-change call, and how notify behaves on this repository, on AArch64, on a Windows Dev Drive and after laptop sleep.
- Whether the GitHub facts now read through gh subcommands can be read with ETags at all.
- Claude Code documentation pages carry no date and were read through a summarizer, partly not to the end. MCP events were not tried, and no one confirmed that a resource notice wakes an idle session.
- Only one AI client's documentation was read in depth; wake routes of the others are unknown.
- The Kubernetes version that made WatchList generally available: one newsletter, and a search result that contradicts it.
- The Windows volume change journal, which might cover the time a watcher was not running, was named and not researched.
- The webhook forwarder's disconnects come from one user's open issue. The two lenses describe the cause differently; both end with the forwarder stopping.
- Which of Connectome's twenty timed refetches show data that a commit announces.
- Smaller waits that look across processes, such as the stop-request file checks at rrd/engine/src/engine/serving.rs:470 and serving/attachment.rs:397, were found and not costed.
- Not checked by the verifier: Nothing was run. The idle cost of the looks, the heartbeat writes and the 200 ms stop look was read from code, not measured.
- Not checked by the verifier: Whether security is enforced in the owner's installed engine, which decides whether the audit writes of C4 happen there.
- Not checked by the verifier: Rank 5's figure of at least six GitHub calls a minute, and the claim that separate reads happen at every prompt, session start and stop.
- Not checked by the verifier: Rank 4's claim that the exit of a waiting command wakes a session, and that this repository already relies on it.
- Not checked by the verifier: Rank 7's claim that the after-tool call carries only the tool's name and outcome.
- Not checked by the verifier: Rank 8's 'other relay' and its own statement about live use; no source was given for it.
- Not checked by the verifier: Rank 2's second walk made while the writer is held.
- Not checked by the verifier: Which of the 18 Connectome files show data that a commit announces.
- Not checked by the verifier: The exact release date of Git 2.55.0, and whether newer Linux kernels allow unprivileged fanotify use that would fit.
- Not checked by the verifier: Page dates for the Microsoft and GitHub documentation; none was visible in what was read, so their age is not established.
- Not checked by the verifier: The Connectome checkout read is commit 0a34d2ae, newer than the revision the engine repository pins; the pinned revision was not read.
