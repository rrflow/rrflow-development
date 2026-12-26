# rrflowDB: research

**Status:** active index
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/research`
**Owner:** the research records about rrflowDB

Names follow [the repository's rule for research](../../../../docs/research/README.md): `<subject>-capability-inventory.md`, `<subject>-architecture-research.md`, `<subject>-comparison.md`.

| Record | What it answers |
|---|---|
| [turso-capability-inventory.md](turso-capability-inventory.md) | what Turso does that is a reference for RRFlow: local copies and sync, concurrent writers, a database for each agent, its PostgreSQL front end, agent memory |
| [project-data-separation-architecture-research.md](project-data-separation-architecture-research.md) | what established systems call, and how they separate, the data that builds a project and the project's own data; agent memory records; role-gated feature flags |
| [postgresql-wire-and-parser-comparison.md](postgresql-wire-and-parser-comparison.md) | what the `pgwire` library and the `sqlparser` already in the lockfile supply toward the PostgreSQL profile: the parser measured on the profile's 738 statements, the wire library read from its own records |
| [memories-tables-vectors-architecture-research.md](memories-tables-vectors-architecture-research.md) | what primary sources say on five subjects: tables on an ordered store, vectors beside rows, memories for AI agents, removing C from a Rust build, and how a storage engine is proven correct; each with what could not be verified |
