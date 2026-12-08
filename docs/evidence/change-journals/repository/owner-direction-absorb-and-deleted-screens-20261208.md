# The owner's later messages of 2026-12-08 recorded

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/owner-direction-absorb-and-deleted-screens-20261208`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-later-messages-of-2026-12-08)

**Starting revision:** `main` after pull request #570.

## Why

The owner gave seven messages after the cap on open pull requests was removed: on direction control between projects in Connectome, on screen text against what the code does, on the theme, on landing every open version, on the cost of the gate, and on the inherited screens that Connectome #136 deleted. A durable direction is recorded in the owner's words. This package changes records only.

## What was read

- Connectome: the three screens that say each project runs its own engine, by search (`src/components/ActionBar/projects.tsx`, `src/features/runtime/engines/engines-view.tsx`, `src/shell/components/App/settings/tabs/Serving.tsx`); the theme file's history (`src/shared/util/ui/mantine.tsx`); the stored `teal-orange` baseline image beside a capture taken that day; the list of files #136 deleted (`git diff --diff-filter=D 40af1927 origin/main`), and its description.
- The owner's words of 2026-12-07 in the [access and query record](../../../roadmap/access-and-query-owner-direction-20261207.md).

Not read: the body of Connectome #136's 370 changed files; its eight changed stylesheets were not captured.

## Changed paths

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the messages, a table of each against `main`, the two owner statements that disagree, two questions, and the fourteenth entry under the changed records.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- Which build the owner saw without the teal theme.
- Whether #136 changed how any remaining screen looks.

## Roadmap and POA&M

No status change.
