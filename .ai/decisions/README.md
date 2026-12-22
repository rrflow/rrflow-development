# Decisions

**The decision records are in [docs/decisions/](../../docs/decisions/README.md).** This page is the pointer to them from `.ai/`, so that everything an AI reads first is found from one folder.

## Why they are there and not here

`docs/` is the repository's one machine-checked set of records, in eight kinds: architecture, **decisions**, objectives, roadmap, open gaps, reference, research, history ([docs/README.md](../../docs/README.md), "Documentation taxonomy"). For every record in it a check verifies its status line, its address and its links, and a generator builds the index and the graph of what links to what. On 2026-12-22 that is 1,532 records and 155 links to decision records from 72 files.

`.ai/` is the working side: what a session did, what is being asked, plans, raw notes, the agents' instructions. Nothing in it is an authority.

Moving the decision records here would take one of the eight kinds out of the checked set, or would mean rebuilding that tooling for a second place. Keeping them there and pointing from here keeps both structures whole.

## The owner's words

2026-12-22: "yes why would we keep that out of the structure that breaks boring predictable if that needs to stay for whatever reason stub it but i cant see why enlighten me". This page is that stub, and the reason.
