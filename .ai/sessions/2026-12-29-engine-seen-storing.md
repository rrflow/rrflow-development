# 2026-12-29: the engine seen storing on this repository, and what it cost

## Asked

- "but first i want to see the engine truly working and storing"

The whole message is in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), with what is built and not built for each part of it.

## Change brief

| | |
|---|---|
| Outcome | the first step of "first": one command that shows a served engine storing and giving back on a real project, and writes what each step cost to a file a person keeps |
| Before | each of memories, rows, branches and counters had its own test; nothing ran them together against an engine serving a real project, and nothing wrote the result down in plain words |
| After | `scripts/dev/real_project/store_proof.py` does, and writes `evidence.md` and `evidence.json` |
| Failure oracle | a step the engine refuses is missing from the file, or stops the steps after it |
| Research | none |
| Stop conditions | anything written outside the folder given to the run; a credential in the evidence (the script writes neither) |

## What changed

| Where | What |
|---|---|
| `scripts/dev/real_project/store_proof.py` | twelve steps, each timed: a memory saved, read back, replaced, listed, found by its own word; a table added and a row written and read back; the project's branches; counts of files, symbols and chunks; storage counters |
| `scripts/dev/real_project/test_store_proof.py` | four tests against an engine that is given, one of whose calls is refused |
| `.github/workflows/ci-reusable.yml` | the gate runs those tests |
| `docs/reference/client/connectome.md` | the command, beside the two other real-project tools |

## The run

A fresh clone of this repository at `93ba15cc8` (4,101 files), installed with `--allow-project-source-read`, served by the debug build of the same revision on Windows. The proof was run about 25 seconds after the engine began listening, while it was reading the project.

| Step | Result | Time |
|---|---|---|
| Save one memory | stored | 656 ms |
| Read it back | same text | 10 ms |
| Save a newer memory that replaces it | stored | 5,059 ms |
| List open memories | the newer one, not the older | 13 ms |
| Find it by its own word | found | 17 ms |
| Add a table and write one row | **refused: deadline exceeded** | 33,183 ms |
| Read that row | not there (nothing was written) | 19 ms |
| Read the project's branches | the checked-out branch and its commit | 147 ms |
| Count files, symbols, chunks | not yet: the first files were not stored | 12 ms each |
| Storage counters | returned | 12 ms |

7 of 12 steps did what they say.

Files the engine had read, counted once a minute after that: 117, 273, 401, 509, 586, 690, 805, 870, 961 in nine minutes, about 95 files a minute on a debug build.

## Surfaced

- **A write waits behind the reading of a project.** While the engine read the project, a memory took 0.7 and then 5 seconds to save, and one row with its table was refused after 33 seconds. Reads stayed between 10 and 20 ms. This is the one writer of [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md), measured from a person's side; it is recorded there.
- The engine logged `attunement follow pass failed: storage conflict: control state changed during attunement` once, at the moment the proof turned the branches feature on. The reading went on afterwards.
- The script's own mistake in the first try: the scratch project was installed without `--instance-registry`, so it was written into the developer's own registry. It was removed with `rrflow delete plan` and `apply`; the registry had 1,395 entries before and after.

## Not done

- The run did not reach the end of the reading. The machine ran short of memory (4.3 GB free of 63; the two largest programs were not this session's) and the session's guard stopped the served engine and the waiting script at 961 files. The proof after a finished reading has not been run.
- The waiting script (scratch, not in the repository) lost its session after ten minutes and recorded nothing for the last twelve.
- Nothing was opened in the Connectome preview build; it is built at Connectome `8bec0417` and was not started.
- The timings are the script's stopwatch around one call each. The engine returns no measurement of its own yet.

## Checks

- `python -m pytest scripts/dev/real_project/test_store_proof.py`: 4 passed
- `python scripts/knowledge/render_navigation.py`, `python scripts/ci/check_documentation.py`: pass
