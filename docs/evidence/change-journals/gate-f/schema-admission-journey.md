# Author and correct a schema in one session

**Status:** active package evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/schema-admission-journey`
**Owner:** [schema ownership, S0](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#54-schema-9-rows)

Start at `0201e068f6524dcf271fedf29d29cc59d6450ece`, with Connectome
`d66a9446`. A user checks an invalid schema, corrects it in the same session,
saves it, and reads back the saved definition. Today the daemon opens a
transaction before binding schema statements. A rejected binding can consume
the session's last transaction slot. The schema authoring and rendering code
lives together inside the syntax parser's folder.

Give rrflowQL's schema authoring and catalogue rendering their own named
boundary. Bind the revision at the authorized transaction snapshot before
publishing a new lease. Preserve terminal replay and actual commit-time
data validation. Extend the owning query-transaction journey and exercise
Connectome against an installed engine. Stop for a changed wire format, a
storage-to-planner dependency or a change that weakens authorization.
S0's wider persisted model and commit ownership remain separate work.
