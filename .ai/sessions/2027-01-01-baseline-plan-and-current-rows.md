# 2027-01-01: the project baseline is planned, and statements read a table's current rows

## Asked

- The outcome that comes before everything else is planned in the code and in the decision records: a project of any size loads, and after a few minutes Connectome shows how its parts link and a view of its vectors.
- The tables and columns that exist in the project are visible, and the project has a relational database of its own: embedded, in Rust, with tables and columns.
- The engine and Connectome work as one.
- No CI work and no further research until that baseline exists.

All of it is in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), section of 2027-01-01.

## Change brief

| | |
|---|---|
| Outcome | OBJ-05 and OBJ-07: a project of any size can be loaded, seen and asked. This branch is the plan of the whole and its first package |
| Before | the plan named no proof; a project of 25,015 files showed nothing in 57 minutes; five rows of a table of this repository took up to 2.5 seconds, and a count of its largest table was refused |
| After | [the plan](../plans/project-baseline.md), five decision records and a proof program exist; statements about the newest state read the rows they need, and a count reads none |
| Failure oracle | `scripts/dev/real_project/load_proof.py` for the baseline; for the package, [its journal](../../docs/evidence/change-journals/gate-f/statements-read-current-rows-20270101.md) |
| Research | none was started. Five specialists read the plan against the code; what they found is in section 12 of the plan |
| Stop conditions | a check failing; an answer that differs between the two ways of reading |

## What changed

| Where | What |
|---|---|
| `.ai/plans/project-baseline.md` | the outcome with today's numbers and targets, six packages in order, their records, operations, stages, parts and failing tests |
| `.ai/decisions/0014` to `0018` | a project of any size loads; its own vectors; the application database as a library first; a project's existing tables are found; upkeep beside the writer |
| `scripts/dev/real_project/load_proof.py` and its targets | loads a clean clone with the installed engine, measures each line of the outcome, and says for each whether it is met |
| `.ai/questions/2027-01-01-the-project-baseline.md` | four questions only the owner can answer |
| The engine, the query language, the store, the contract | package 1, in [its journal](../../docs/evidence/change-journals/gate-f/statements-read-current-rows-20270101.md) |
| `scripts/dev/land.py`, `scripts/dev/prompt_log.py` | the checks build without debug information, as CI did; the check for quoted prompts takes 34 seconds instead of an hour |

## Shown

| What | How |
|---|---|
| Where the baseline stands | the proof with today's engine on a clean clone of this repository: 0 of 15 lines met. The engine listens after 166.8 seconds, no file is readable after 12 minutes, four operations do not exist |
| Package 1 the release build served on a clean clone of this repository: five rows of any table in 6 to 7 milliseconds and its number of rows in 5, where the build before it took up to 2.5 seconds or refused. `verify --level full` counted its 10 tables again and found no difference |

## Checks

`python scripts/dev/land.py check` on this branch. Its result is in the pull request.

## Not done, and found

- Loading itself is unchanged by this branch. It is package 2, and the next one.
- Package 3, the vectors, waits for the first of the four questions.
- Connectome reads the schema and the rows through the pinned contract; its change to this contract is a pull request of its own.
