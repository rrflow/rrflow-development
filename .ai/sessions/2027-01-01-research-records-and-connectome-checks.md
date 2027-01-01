# 2027-01-01: fourteen research records linked, and Connectome's checks run from this machine

## Asked

Every branch merged into `main` and absorbed, in both repositories ([the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), sections of 2027-01-01).

## Change brief

| | |
|---|---|
| Outcome | tooling and records; no product code of the engine, no roadmap status |
| Before | ten research records lay on a branch that no index linked, four more were not written; the landing command had never been run on Connectome |
| After | fourteen records are in `main`, each in its boundary's index; the landing command runs Connectome's checks and names the ones that belong to a release |
| Failure oracle | a record that no index links; a check that fails and whose output is lost |
| Stop conditions | a check failing |

## What changed

| Where | What |
|---|---|
| `docs/research/`, `.ai/docs/rrflowlsm/research/`, `.ai/docs/rrflowdb/research/` | fourteen decisions, each researched from three sides, ranked, and its claims checked at their sources. Each index says what a record answers and what it ranks first. They decide nothing |
| `scripts/dev/land.py` | all that a check said is kept in `target/land/`; its output no longer ends the run on a character the console cannot show; with `--connectome`, staging the shipped engine and two process tests are named as not run, because they take only the release build of the pinned revision, and the two jobs that build the app's test program take turns |
| `docs/operations/ci.md` | the same, where the landing is described |

In Connectome, with the grouping of its Engine feature and developer kit: the sidebar fault below.

## Found

- **A test that failed now and then had found a fault.** The menu of a sidebar area opens 250 ms after the pointer rests on it, also when the area was clicked in the meantime. It lay over the first tabs of the page that had just opened. A click now closes it. The new test failed before the change and passes after it.
- **One port in sixteen is broken on this machine, and the engine's is one of them.** About half the packets sent on a loopback address from a port whose high byte ends in 5 are lost: 9472 to 9727, and the same 256 ports in every 4,096. 9471 and 9728 are clean. Windows sends such a packet again after 0.3 seconds, then after twice as long each time, and gives up after 19 seconds. The engine was served on 9477.
  - RRFlow takes no part in it: two sockets of one small program show it, a named pipe beside them does not, and UDP loses nothing.
  - The cause is a packet capture driver, Npcap 0.9982 of July 2019, which Nmap 7.80 installed here on 2026-11-15. For every loopback packet that arrives it puts a copy without its IP header on the way out and holds the packet back if Windows takes the copy ([`Loopback.c`, `NPF_NetworkClassify`](https://github.com/nmap/npcap/blob/v0.9982/packetWin7/npf/npf/Loopback.c)). Windows takes it when its first byte reads as the length of an IP header, and that byte is the high byte of the port it came from. Which of two handles the copy goes through is read from a variable that is set only for the driver's own packets, which fits about half being lost rather than all. [Release 0.9988](https://github.com/nmap/npcap/blob/master/CHANGELOG.md) of March 2020 removed the copying.
  - This is read in the driver's source and fits every port measured. It is not yet proven by taking the driver away, which needs an administrator.
  - Until then a browser test or a person's click can still meet it, because one in sixteen of the callers' own ports is broken too. A test that fails with a reset connection or a start that is not answered is first held against this.
- The checker of the second research run holds three of its decision records back until the owner has said what one order for all commits means and the audit record's place in a commit is settled.

## Checks

`python scripts/dev/land.py check` on this branch, and `python scripts/dev/land.py check --connectome` on Connectome's. Their results are in the pull requests.
