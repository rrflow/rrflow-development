# rrflowQL transactions and joins

**Status:** active implementation reference; final transaction port and native access-path convergence remain incomplete
**Coordinate:** `rrflow://rrflow-instance/data/reference/query/transactions-and-joins`
**Owner:** implemented same-stamp equi-join and bounded mutation-program behavior

This record describes current behavior; it does not create another transaction
coordinator or claim transport and SDK conformance. `RrdEngine` remains the
[single authority](../../../.ai/decisions/0001-single-engine-authority.md), roadmap
[Gate C](../../roadmap/rrflow-1.0.md#gate-c--establish-the-sole-hybrid-persistent-rrflowkv-substrate)
owns the final transaction and semantic-commit substrate, and
[Gate F](../../roadmap/rrflow-1.0.md#gate-f--connect-rrflowkv-to-arrowdatafusion-correctly)
owns streamed analytical execution.

## Same-stamp equi-joins

The implemented read form is:

```text
FROM <source> JOIN <source> ON <left-field> = <right-field>
AT VALID <time> KNOWN <cursor|HEAD>
[WHERE <predicate>] PROJECT <fields> [LIMIT <rows>]
```

Binding resolves both sources against one captured catalogue and requires at
least one compatible value type for the join fields. Output fields are
qualified as `left.<field>` and `right.<field>`. Null values never join.

Current execution reads both source snapshots at the same authenticated
valid-time and known-at coordinate, evaluates a deterministic equi-join, and
feeds the result through the existing DataFusion filter, projection, and
semantic-limit path. Output is identity-ordered and emitted in deterministic
bounded batches. If intermediate cardinality exceeds `max_rows`, execution
fails instead of returning a partial join.

This implementation proves one-stamp semantics but still reconstructs broad
source state from the runtime log and materializes Arrow input. It does not
implement cost-based join order, page-level pushdown, or streaming native
sources. Outer and cross joins, aliases, aggregates other than `COUNT(*)`,
and subqueries are not accepted syntax. `WHERE` conditions, `ORDER BY`,
`OFFSET` and `COUNT(*)` apply to joined rows as to any other
([multi-model reads](multi-model.md#conditions-ordering-paging-and-counting)).

## Bounded mutation programs

The implemented program form is:

```text
BEGIN;
MUTATE $first;
MUTATE $second;
COMMIT;
```

`CANCEL` may replace `COMMIT`. A program contains at most 256 unique mutation
bindings and at most 64 KiB of text. It canonicalizes to one stable form and
rejects malformed, empty, duplicate, or unbound statements. Bindings reuse the
provider-neutral `TransactionMutation` contract for schema, claim, record,
relation, event, vector, series, geospatial, object, and retirement mutations;
the request bounds their combined encoded payload.

`RrdEngine::execute_query_transaction` parses, validates, and binds the entire
program before opening a transaction. It then uses the existing authenticated
begin, commit, or abort operations, including authorization, leases,
idempotency, read-stamp compare-and-swap, runtime hash-chain, and audit
behavior. `COMMIT` submits one mutation list; `CANCEL`, a validation failure,
or a rejected mutation publishes no data mutation. The begin record is bound
to the canonical program and ordered-mutation digest. Exact retry returns the
same transaction and receipt, while a changed program under the same key
conflicts.

### Schema statements

Schema statements come before the first `MUTATE` and need no binding:

```text
BEGIN;
TABLE prompt document (title string REQUIRED UNIQUE, score decimal);
TABLE answer relational (body string REQUIRED) OPEN;
TABLE caused graph_relation FROM prompt TO answer|prompt (weight decimal)
  UNIQUE PAIR MAX OUT 1 MAX IN 3;
DROP TABLE draft;
MUTATE $first;
COMMIT;
```

`TABLE <kind> <model>` declares or replaces one table. The model is
`document`, `relational`, `graph_node`, `key_value`, `reasoning_record`,
`lifecycle_record` or `graph_relation`. A field has one type (`null`, `bool`,
`integer`, `unsigned`, `decimal`, `string`, `digest`, `list` or `map`) and
may be `REQUIRED` or `UNIQUE`. A table refuses undeclared fields unless it is
`OPEN`. A `graph_relation` names the kinds it joins with `FROM` and `TO`, and
may limit pairs and counts with `UNIQUE PAIR`, `MAX OUT n` and `MAX IN n`;
its fields cannot be `UNIQUE`. `DROP TABLE <kind>` removes a table and fails
if the table is not declared.

The engine lowers every schema statement in a program into one schema
revision: the current schema with those changes applied, at the next revision
number, with the canonical statements as its migration text. That revision is
the first mutation of the same commit, so the program's own `MUTATE`
statements are checked against it. The commit refuses the revision if another
revision landed first or if current data breaks it, such as a new required
field or a dropped table that still has rows.

An exact retry of a schema program whose commit already landed returns the
stored receipt, marked as a replay, without lowering the statements again;
lowering again would build the revision after the one the program produced.

The program deliberately uses typed mutation bindings instead of introducing
a second data-mutation grammar. Direct textual create/update/delete forms and
interactive read-your-writes statements are not implemented. Any future HTTP,
WebSocket, SDK, MCP, GraphQL, or Connectome projection must lower to this same
engine operation rather than create adapter-owned transaction state.

## Verified implementation boundary

The focused corpus proves parser canonicalization and rejection, same-stamp
equi-join equality against its reference result on rrflowMX and rrflowKV,
bounded intermediate cardinality, one-row output batching, and rrflowKV
close/reopen. Engine tests prove commit, cancel, rejected mutation, missing
binding, exact retry, authorization denial, audit coordinates, and persistent
reopen through the existing transaction authority.

These tests do not prove Gate C's final point/range transaction port, one
atomic record/graph/index physical batch, or Gate F's streamed rrflowKV Arrow
provider. Those remain required before this behavior can be treated as the
finished persistent analytical path.
