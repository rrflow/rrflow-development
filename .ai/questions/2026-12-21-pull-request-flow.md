# Question for the owner: one pull request at a time, or several built on each other

Open this page in the editor's preview (Ctrl+Shift+V) to see the colours.

<span style="color:#0969da"><b>UNCLEAR</b></span> You asked for "views for both so we can decide on what to have as our default". This page shows both ways on the real pull requests of 21 December. The numbers are from GitHub.

**State:** <span style="color:#1a7f37"><b>answered 2026-12-21: make it a default set in a view</b></span>. Your words: "we need to have UI and internal dev flows that allow us to maximize AI and its capabilities and offer swarm where we then provide the full guidance to that results in notifications on CI etc if they have it enabled so AI does not waste on polling", and "give me UI to set the defaults isnt that how real devs do it?". Until that view exists I use option A and do not ask GitHub again and again whether checks have finished

## What the two ways are

- **One at a time.** A pull request is opened, its checks run, it merges. Only then does the next one start.
- **Built on each other.** While the first one's checks run, the next is started on top of it, and so on. Each still merges only when its own checks pass.

## Both ways, as they happened that day

| | One at a time | Built on each other |
|---|---|---|
| Which pull requests | 639, then 640 | 641, 642, 643, 644 together; then 645, 646 together |
| Time from opening to merged, each | 6 and 9 minutes | 8, 11, 8 and 4 minutes; then 2 and 3 minutes |
| Time for the whole group | one after the other: the second could not start until the first had merged | all four merged within 14 minutes of the first being opened |
| What you see when you open one on GitHub | <span style="color:#1a7f37"><b>only its own files</b></span>: 24 and 23 | <span style="color:#d1242f"><b>its own files and those of the ones below it</b></span>: 642 showed 24 files, and 2 were its own |
| If the first one fails its checks | <span style="color:#1a7f37"><b>nothing else is affected</b></span> | <span style="color:#d1242f"><b>everything built on it waits, and may need redoing</b></span> |
| What went wrong that day | nothing | <span style="color:#d1242f"><b>646 merged while I was still adding your answers to it</b></span>; the answers needed a pull request of their own (647) |

## What each is good for

| | Good | Bad |
|---|---|---|
| One at a time | each change is seen alone; a failure stops only itself; the history reads as a clean series | waiting: each set of checks takes 2 to 11 minutes, and for code with a slow build much longer |
| Built on each other | no waiting between subjects that follow from each other | harder to read on GitHub; one failure holds up the rest; easy to merge something before it is finished |

## The files

- The written rule today: [AGENTS.md](../../AGENTS.md), line 215: the number of open pull requests "is not limited" (2026-12-08).
- Your statement of 16 December, "one PR open at a time": in no file of the repository.

## The options

- **A. One at a time for code; built on each other only for records and documents.** Code is where a failure costs most and where a reviewer needs to see one change alone.
- **B. One at a time, always.**
- **C. Built on each other whenever the subjects follow from each other,** for code too.

What I would choose: **A**, with one more rule that the mistake above shows is needed: a pull request is not set to merge by itself until everything meant for it is in it.

**Your answer:** <span style="color:#1a7f37"><b>answered 2026-12-21: make it a default set in a view</b></span>. Your words: "we need to have UI and internal dev flows that allow us to maximize AI and its capabilities and offer swarm where we then provide the full guidance to that results in notifications on CI etc if they have it enabled so AI does not waste on polling", and "give me UI to set the defaults isnt that how real devs do it?". Until that view exists I use option A and do not ask GitHub again and again whether checks have finished
