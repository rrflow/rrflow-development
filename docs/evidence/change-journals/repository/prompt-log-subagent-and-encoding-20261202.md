# The prompt log keeps only the owner's words, decoded as UTF-8

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/prompt-log-subagent-and-encoding-20261202`

**Owner:** the owner-prompt capture of the [owner direction capture journal](owner-direction-capture-20261129.md); direction in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02

**Starting revision:** `main` at `18892e5e6`.

## Why

On 2026-12-02 the owner sent back, as an item of work: "the hook that saves your prompts to .ai/chats/2026-12-02.md also saved the subagent's report as if you'd written it."

## What was read

- `scripts/dev/prompt_log.py`, `scripts/dev/test_prompt_log.py`, the hook entry in `.claude/settings.local.json` (`python …/prompt_log.py capture 2>/dev/null || true`), and every file in `.ai/chats/`.
- **A subagent's report was saved as an owner prompt.**
  - The harness delivers a subagent's report in the owner's turn, framed as `<agent-message from="…">`.
  - `owner_text` refused `<task-notification` and other harness frames, but not this one. So the hook (`capture`) and the transcript reader (`backfill`) both saved it.
  - `.ai/chats/` held 88 such entries, from 2026-10-24 to 2026-12-02. All 88 begin with `<agent-message from="`.
- **The owner's non-ASCII characters were saved mis-decoded.**
  - `main` passed `sys.stdin` to `capture`. On Windows, Python decodes a piped text stdin in the ANSI code page (cp1252), but the hook payload is UTF-8.
  - The owner's "—" of 2026-12-02 was saved as "â€”". One entry of 2026-11-30 was saved the same way.

## Change

- **`scripts/dev/prompt_log.py`.**
  - `<agent-message` is in `NOT_OWNER_TEXT`.
  - `main` passes `sys.stdin.buffer`, and `capture` reads the payload as bytes, which `json.load` decodes as UTF-8.
- **`scripts/dev/test_prompt_log.py`.**
  - `test_a_subagent_report_is_not_an_owner_prompt` covers `owner_text`, a transcript record, and `capture`.
  - `test_the_hook_reads_its_utf8_payload_whatever_the_console_code_page` gives `main(["capture"])` a cp1252 text stdin over a UTF-8 payload.
  - The existing capture test passes bytes.
- **`.ai/chats/` (local, not in Git).** A one-off script outside the repository did three things:
  - removed the 88 entries `owner_text` now refuses;
  - re-decoded the two entries whose text round-trips cp1252 to UTF-8; text the owner typed correctly does not round-trip and is unchanged;
  - recomputed each changed entry's fingerprint, so a later `backfill` does not add it twice.

  A second dry run found nothing to change.

## Verification (Windows, local)

- `python scripts/dev/test_prompt_log.py`: 5 passed.
- **Against the previous `prompt_log.py`** (`git show HEAD:`, copied to a scratch folder with the new tests), both new tests fail:
  - the subagent report is returned as owner text;
  - the payload is saved as `ORDER BY â€” OFFSET`.

## Not covered

- **The direction record's quotations.** The owner direction records quote prompts from `.ai/chats/`. Their quotations were not re-checked against the repaired files.
- **Other mis-decoding.** An entry mis-decoded in a way that does not round-trip through cp1252 would not be found by the repair.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none.
