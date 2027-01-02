# rrflowQL multi-model reads

**Status:** active implementation reference; native persistent access-path convergence remains incomplete
**Coordinate:** `rrflow://rrflow-instance/data/reference/query/multi-model`
**Owner:** implemented rrflowQL source families, temporal coordinates, traversal, and typed-predicate behavior

This record describes current query behavior. It does not declare the native
multi-model, Arrow/DataFusion, or persistence objectives complete. The
[system overview](../../architecture/system-overview.md#native-multi-model-boundary)
owns the accepted boundary, the
[engine data-flow record](../../architecture/engine-data-flow.md#current-implementation-boundary)
owns the present-versus-target distinction, and roadmap
[Gates C, E, and F](../../roadmap/rrflow-1.0.md#gate-c--establish-the-sole-hybrid-persistent-rrflowkv-substrate)
own convergence and evidence.

## Implemented source families

### Result identity and typed references

Record and relationship references are the typed pair `(kind, id)` within an
engine scope. Result and context identity components escape `%` as `%25` and
`:` as `%3A` before joining with `:`. Thus `record:a%3Ab:c` and
`record:a:b%3Ac` remain distinct; `kind` and `id` result fields retain their
original values. Traversal `path` entries use the same escaped pair. Series
result identity is the sample's own `(kind, id)`, not its observation time or
series ID. Claim results and context use the same opaque SHA-256-based claim
identity; it is a digest, not a reversible reference or a mathematical proof
that collisions cannot occur. IDs are scoped to their engram/read stamp.

Derived query indexes record result identity version 2. An older index without
that version is not selected for queries; the authorized `ensure` operation
rebuilds it from authoritative rows. The public index snapshot reports
`identity_rebuild_required`, and unique constraint enforcement stays active.
Native references permit more characters than the public `DataReference`
contract and query source-kind grammar currently accept; see
[POAM-005](../../poam/rrflow-1.0-alpha/poam-005.md).

rrflowQL is the relational query surface over rrflowDB records and their
relationships. A record identity is its table/kind and ID within its engram.
Graph-shaped views and adjacency access paths are derived from relationships;
they are not a separate database or an extra record-identity authority.
Project files and an existing project PostgreSQL database are distinct
potential source bindings: the latter requires an explicitly configured and
authorized [knowledge-path adapter](../data/knowledge-connectors.md), and is
not implemented merely by parsing a query. Separately, native rrflowDB's
[PostgreSQL compatibility profile](../protocol/postgresql.md) remains target
work, not a claim that this query form speaks PostgreSQL.

The current bounded native query supports a SQL-like `SELECT` projection
before `FROM`, including a join to a relationship source:

```text
SELECT left.id, right.to_id
FROM record:document JOIN relation:depends_on ON id = from_id
AT VALID $when KNOWN HEAD WHERE left.status = $status
```

This form lowers to the same query, read stamp, planner, execution budgets and
canonical representation as the existing `FROM ... PROJECT` form. It requires
the native source and temporal syntax shown; it is not PostgreSQL SQL or a
claim of PostgreSQL compatibility. Unsupported SQL fails rather than being
silently approximated. The `SELECT` form accepts relational sources and does
not expose the traversal source as a table.

The current established source families are:

- `record:<kind>` for bitemporal records;
- `relation:<kind>` for directed typed relations;
- `event:<kind>` for immutable cursor-addressed events;
- `claim` or `claim:<predicate>` for resolved bitemporal claims;
- `series:<kind>` where `<kind>` is the referenced series-record kind;
- `geo:<kind>` where `<kind>` is the geospatial value's reference kind;
- `vector:<kind>` for stored vectors, where `<kind>` is a table declared with
  the vector model; each row carries the vector's `id`, `kind`, `subject_kind`,
  `subject_id`, `collection_id`, `vector_name`, `field`, `dimensions`,
  `valid_from`, `valid_to` and the properties its table declares, but not the
  vector's values;
- `traverse:<relation> START <kind>:<id> [TO <kind>:<id>] DIRECTION
  <OUTGOING|INCOMING|BOTH> DEPTH <1..32> [EDGE WHERE <field> <op> <value>
  [AND ...]]` for bounded recursive graph expansion, or, with `TO`, a
  shortest-path search; and
- `pattern START <kind>:<id> STEP <relation> <OUTGOING|INCOMING|BOTH>
  [EDGE WHERE ...] [STEP ...]` for every path that takes one edge per step,
  in order, over 1 to 8 steps; and
- `schema:table`, `schema:domain` and `schema:category` for the schema in
  force at the `KNOWN` cursor, described from inside rrflowQL. See
  [Describing the schema](#describing-the-schema).

Traversal start IDs that begin with a digit or contain query punctuation or
whitespace must be double-quoted, for example `START node:"123abc"`. Existing
unquoted word IDs such as `START node:alpha` remain valid. Quoted IDs use the
same string escapes as query literals and remain subject to runtime identity
validation. The canonical query quotes an ID when necessary to preserve it.

### Describing the schema

`FROM schema:<section> AT VALID <t> KNOWN <cursor>` returns one row per table,
domain or category of the schema in force at the known cursor, read through
the same stamped pipeline, budgets, `WHERE`, `ORDER BY` and `PROJECT` as any
other source. A schema has no valid time, so `AT VALID` does not narrow these
rows; `KNOWN <n>` describes the schema as it was at cursor `n`. Like every
read, it is refused when no schema is visible at that cursor. A schema
section is not an index source.

| Section | Columns |
|---|---|
| `schema:table` | `table`, `model`, `mode`, `open`, `domain`, `tags` (list of `{category, tag}`), `properties` (every declared field and its rule), `record`, `relation`, `event` (the model's own definition, or null), `statement`, `schema_revision` |
| `schema:domain` | `domain`, `title`, `description`, `parent`, `statement`, `schema_revision` |
| `schema:category` | `category`, `title`, `description`, `targets`, `cardinality`, `open`, `tags` (map of tag to `{title, description}`), `statement`, `schema_revision` |

`statement` is the part's own rrflowQL text as the engine prints it; a
category's text carries its `TAG` statements after its `CATEGORY` statement.
Row identities are `schema:<section>:<name>`.

```text
FROM schema:table AT VALID 0 KNOWN HEAD WHERE model = "document" PROJECT table, statement
```

The six data families and traversal syntax use explicit `AT VALID` and
`KNOWN` coordinates. Binding uses a captured schema and read stamp, planning
is content-addressed, and execution enforces scan, row, output, and batch
budgets. Series rows expose sample identity, series identity, observation
time, and a typed scalar value. Geospatial rows expose identity, subject,
field, validity, geometry kind, and point or bounding-box coordinates as
canonical decimal values. `PROJECT *` can expose custom properties, while
only the current built-in series and geospatial fields are bindable for
explicit projection and filtering.

Traversal validates the start and relation types against the captured schema,
uses the bitemporal graph snapshot visible at the requested coordinates,
orders relations canonically, returns the first deterministic shortest path to
each reached node, and suppresses cycles with a visited set. Direction and a
maximum depth are mandatory. Each row exposes its depth, reached node, edge,
endpoints, and complete node path.

With `TO <kind>:<id>` the traversal is a shortest-path search. It stops
reading at the level that reaches the target and returns only the target's
row, whose `path` is the fewest-hops path and whose `depth` is its length; it
returns no row when the target is not reached within the depth. The row is
the same one the full traversal returns for that node. The target must differ
from the start and be an endpoint type of the relation. Paths are counted in
hops; a path weighted by an edge field is not implemented.

`START EACH <kind>` walks once from every current record of the type and is
allowed only as a join's right side, as `FROM record:<kind> JOIN
traverse:<relation> START EACH <kind> DIRECTION … DEPTH <n> ON id =
start_id`. Each walk returns the rows the same traversal from that one record
returns, plus `start_kind` and `start_id`, so the join pairs every record with
the rows of its own walk, in record order. The left side must read the start
type, the join must be `ON id = start_id`, and `TO` is refused, so a walk is
never paired with a record it did not begin at. Every current record of the
type is walked: a `WHERE` on the left record's fields filters the joined rows
afterwards and does not narrow the walks. All the walks together count
against the query's input-row budget. A `pattern` takes `START EACH <kind>`
the same way, under the same rules; its rows add `start_kind` and
`start_id` to the pattern's own fields.

`EDGE WHERE` decides which edges the traversal walks. Each comparison names a
declared property of the relation and a literal value; up to 16 comparisons
join with `AND`. An edge that fails any comparison is not walked, so the nodes
beyond it are reached only through other edges, at the depth and by the path
those edges give. This is different from a `WHERE` on the result rows, which
drops rows after the walk and cannot open a path the walk did not take. The
comparisons follow `WHERE` semantics: a missing or null property is unequal to
every value and fails every ordering, ordering takes integer, unsigned-integer
or string values of the property's own type, and an ordering against `null` is
refused. Binding refuses a field the relation does not declare and a value of
the wrong type. `EDGE WHERE` combines with `TO`: the shortest path is the
fewest hops over the admitted edges. It does not take parameters, `OR`, `NOT`,
`IN` or `MATCH`; a node filter during the walk is not implemented.

A `pattern` returns one row for every path from its start that takes one
edge of each step's relation, in that step's direction and passing that
step's `EDGE WHERE`, in order. A path never takes the same edge twice, but
it may reach a node again over a different edge, so two `knows` steps from
`ann` can return to `ann`. Unlike a traversal, a pattern does not keep only
the first path to each node: two paths to the same node are two rows. Each
row exposes `depth` (the number of steps), the end node's `node_kind` and
`node_id`, the `path` of nodes and the `relations` it took, in order. Rows
come in relation-reference order at each step. Binding refuses a start that
is not a record-like table, an unregistered relation, an `EDGE WHERE` as for
a traversal, and a step that cannot follow the one before: its relation must
leave, in its direction, from a kind the previous step can reach. A pattern
reads its start and, step by step, the adjacency of the nodes the previous
step reached, as a traversal does. If it matches more paths than the
input-row budget allows, it fails rather than returning some of them. A
pattern cannot be a SELECT or index source, and GraphQL does not lower to
one. Branching patterns, filters on the nodes a step reaches, variable-length
steps and a target are not implemented.

Filters preserve a typed comparison operator through parsing, binding, plan
digests, and execution. The grammar supports `=`, `!=`, `<`, `<=`, `>`, and
`>=`. Equality and inequality work for every type accepted by the selected
field. Ordering currently fails closed unless both values have the same
integer, unsigned-integer, or string type. Decimal and mixed-type ordering are
rejected during binding. Only `cursor = <unsigned>` selects the exact event
cursor path; other cursor comparisons retain the current authoritative scan.

### Conditions, ordering, paging and counting

Added on 2026-12-02 ([journal](../../evidence/change-journals/gate-f/ql-order-offset-count-20261202.md)):

```text
FROM <source> AT VALID <time|NOW> KNOWN <cursor|HEAD>
[WHERE <condition>] PROJECT <*|fields|COUNT(*)>
[ORDER BY <field> [ASC|DESC] [NULLS FIRST|LAST] {, ...}] [LIMIT <rows>] [OFFSET <rows>]
```

- **NOW** (2027-01-01).
  - `AT VALID NOW` is the engine's own clock, read after the state the statement reads was fixed. It is one moment for the statement and its subqueries, and the answer names it as `valid_at`. With `KNOWN HEAD` it asks for the newest state, whatever the caller's clock says.
  - A live query refuses it: a row that becomes valid between two polls would be reported by neither. An index definition and GraphQL take a number.

- **WHERE.**
  - A condition combines comparisons with `AND`, `OR`, `NOT`, parentheses, `<field> IN (<values>)` and `<field> NOT IN (<values>)`.
  - Precedence is SQL's: `NOT`, then `AND`, then `OR`. One `IN` lists 1 to 1,024 values, and a WHERE holds at most 256 condition nodes nested at most 32 deep.
  - Conditions are two-valued, like `!=`: a null field is unequal to every value, so `NOT (a = 1)` matches exactly what `a != 1` matches, nulls included. `IN (..., null)` also matches a null field.
  - An optional property accepts `null` in a comparison, so `owner = null` tests absence.
  - `<field> MATCH "words"` ranks by BM25 the rows whose text holds any of the analysed words; `MATCH ANY` is the same. `MATCH ALL "words"` ranks only the rows holding every distinct analysed word, with the same scores and order, and `LIMIT` keeps that many of those rows. A query whose words analyse to nothing returns no rows.
  - `MATCH` stays a top-level `AND` condition; it is refused inside `OR`, `NOT` or parentheses, and a query holds one.
  - Plain comparisons joined by `AND` are kept as they were, so index, identity and commit-index planning read them unchanged. The other conditions only narrow what they admit, and every condition is evaluated in DataFusion.
- **ORDER BY.**
  - Rows sort by the keys, then by identity, so every order is total and repeatable.
  - Nulls follow PostgreSQL's default: after every value ascending, before every value descending. `NULLS FIRST` and `NULLS LAST` override it.
  - A key must be a typed field whose non-null values have one bool, integer, unsigned, string or digest type. A decimal is stored as text and would sort lexicographically, and a mixed-type field has no single order, so both are refused at binding.
  - With `MATCH`, the BM25 score orders the rows and `ORDER BY` is refused.
- **OFFSET and LIMIT.** `OFFSET` skips rows after ordering and before `LIMIT`. Pages of `LIMIT n OFFSET k` over one read stamp cover every row exactly once.
- **GROUP BY and totals.**
  - `PROJECT k, COUNT(*), COUNT(f), SUM(f), MIN(f), MAX(f), AVG(f) GROUP BY k` returns one row per distinct key tuple, with up to 8 keys and 16 totals. `PROJECT k GROUP BY k` returns the distinct keys. `PROJECT` must name every key once and no other plain field; `SELECT` takes the same list.
  - A total is named `count` for `COUNT(*)`, otherwise by its function and field (`sum_points`); `AS name` renames it. Two outputs may not share a name.
  - WHERE narrows the rows before they are grouped. A null key value is one group of its own.
  - `COUNT(f)` counts non-null values. `SUM` and `AVG` take one integer or one unsigned type: each value widens to a 128-bit decimal before it is added, so a sum is exact; it keeps its field's type when it fits and is otherwise a decimal. `AVG` is a decimal rounded half away from zero to 12 places. `MIN` and `MAX` take one bool, integer, unsigned, string or digest type. A decimal field is refused for all four: it is stored as text and would be added or compared wrongly. A total over no value is null.
  - A group's identity is `aggregate:group` followed by each key's value; it is not a stored row's identity.
  - `ORDER BY` names keys or totals other than `AVG`; groups then order by their keys, so the order is total. `LIMIT` and `OFFSET` page the groups.
  - With no `GROUP BY`, totals return exactly one row, identity `aggregate:all`, even when no row is admitted, and refuse `ORDER BY`, `LIMIT` and `OFFSET`.
  - With `MATCH`, only `COUNT(*)` is answered: the rows the ranking returned. Other totals and `GROUP BY` over `MATCH` are refused.
  - Totals are computed in DataFusion. The number of all rows of a table in its newest state is what commits keep for it, and no row is read. The count and materialized-view indexes are not used to answer them.
  - `HAVING <condition>` keeps groups by their keys and totals, named as `PROJECT` names them. It runs after grouping and before `ORDER BY`, `OFFSET` and `LIMIT`, so paging counts only the groups kept. With totals and no `GROUP BY` the one row is returned or not.
- **Authorization.** A data policy with allowed fields denies a query whose WHERE, ORDER BY, GROUP BY or total names a field outside them; filtering, sorting or totalling a hidden field would reveal it. `ORDER BY` may name a total, whose own field is checked. `COUNT(*)` reads no field and counts only the rows the row policy admits.
- **Index definitions.** Conditions, `ORDER BY`, `OFFSET`, `GROUP BY` and totals are query clauses; an index definition holds plain comparisons joined by `AND`.
- **What a query reads** (2027-01-01).
  - About the newest state of one record or relation table: the table's current copies, in pages, until the query has its rows, and then the authenticated version of each row it returns. `LIMIT 5` reads one page. A filter on a field without an index, `ORDER BY`, a total and a group read every copy, one key each.
  - About an earlier moment, over a join or a walk, or from another source: the source family at its read stamp, within `max_input_rows`, as before. An ordered index scan is later work.

### Computed values, LEFT JOIN and subqueries

Added on 2026-12-12 ([journal](../../evidence/change-journals/gate-f/rrflowql-expressions-and-clauses-20261212.md)):

```text
PROJECT title, qty * price - coalesce(discount, 0) AS due, upper(trim(note)) AS label
WHERE due > 0 AND length(note) < 20
PROJECT customer, SUM(qty * price) AS gross GROUP BY customer HAVING gross > 100
FROM record:order LEFT JOIN record:customer ON customer = id AT VALID … KNOWN HEAD
WHERE customer IN (FROM record:customer AT VALID … KNOWN HEAD WHERE tier = "gold" PROJECT id)
WHERE price > (FROM record:order AT VALID … KNOWN HEAD PROJECT MIN(price) AS floor)
PROJECT title, fn:slugify(title) AS slug
```

- **Arithmetic.** `+`, `-`, `*`, `/` and `%` over integer and unsigned values, with `*`, `/` and `%` binding tighter and parentheses as written. It is exact: a result outside its type, or a division by zero, stops the query and names the row. A result is unsigned only when both sides are unsigned and the operator is not `-`; otherwise it is an integer. `/` truncates toward zero. A null operand gives null. Decimals are compared but not calculated with. Because `-` and `/` are legal inside the identifiers a query names elsewhere, they are operators only where a value is read: `qty-1` there is `qty - 1`.
- **Functions.** `lower`, `upper`, `trim`, `length` (characters of a string, entries of a list or map), `concat` (skips null), `substring(text, start[, length])` counted in characters from 1, `replace`, `starts_with`, `ends_with`, `contains`, `abs`, `coalesce` (first value that is not null). A null argument gives null except in `concat` and `coalesce`.
- **Computed columns.** `expression AS name` in `PROJECT`, also after `*`. The name then stands where a field does: in `WHERE`, `GROUP BY`, `ORDER BY`. `field AS name` renames. A name cannot be a field of the source. A total takes an expression and then needs its `AS` name. A total itself is not part of an expression; `HAVING` reads it by name.
- **Comparing computed values.** `WHERE` and `HAVING` compare an expression with an expression. Numbers compare by value across integer, unsigned and decimal; strings by their bytes. If either side is null the comparison is unknown, the row is not kept, and `NOT` of it is unknown too. A plain `field = value` keeps its two-valued meaning, also beside one. A value that is true or false stands alone as a condition, `WHERE starts_with(title, "Doc")`, and means the same as comparing it with `true`.
- **Evaluation.** Every computed value is worked out for every row the source returns, after the join and before `WHERE`. A query that computes a value reads its source and uses no index.
- **LEFT JOIN.** Every left row is kept. One with no pair, or with no value in its join field, appears once with null in each `right.` field, so `WHERE right.id = null` finds the rows with no pair. A join field that an optional property leaves absent is a null key; before this change it stopped an inner join with an integrity error.
- **Subqueries.** A whole query in parentheses that returns one column: one projected field, one total, or one `GROUP BY` key (its distinct values). After `IN` it gives the list (at most 1,024 different values; none means nothing is in it and everything is `NOT IN` it). Where a value stands it gives its one value, null for no row, and more than one row is refused. It cannot read the outer row. It runs first, at the outer query's read stamp and inside its storage budget, and its result takes its place in the plan. At most 8 in a query, nested 3 deep. `EXPLAIN` belongs to the outer query.
- **Stored functions.** `fn:name(argument)` runs a function of the engine's function catalogue on each row; with several arguments the function receives a list. Only a function with no capability is callable. The caller needs the function-execute permission as well as query-execute. The plan names the function's revision and definition digest. One query makes at most 10,000 calls. No receipt is written for a call.
- **Authorization.** A data policy with allowed fields denies a query that computes from a field outside them, in any clause. It is applied to every subquery as it is to the outer query, so a subquery sees only the rows and fields the caller may read. With `*`, the caller's allowed fields and the computed columns are returned.
- **Not taken here.** A live query, an index definition and GraphQL refuse a subquery and a stored function; they take the rest.
- **Comments.** `--` to the end of the line, and `/* … */`, where a word would begin. The canonical query the engine echoes holds none.

### Stored parameters

Added on 2026-12-13 ([journal](../../evidence/change-journals/gate-f/rrflowql-stored-parameters-20261213.md)):

```text
PARAM tax_rate VALUE 0.2 DESCRIPTION "VAT, as a fraction"
PARAM regions VALUE ("north", "south", null)
PARAM limits VALUE MAP ("low" 1, "high" 10)
DROP PARAM tax_rate
FROM schema:parameter AT VALID 1 KNOWN HEAD PROJECT parameter, value, value_type, value_text, description
FROM record:order AT VALID $as_of KNOWN HEAD WHERE region IN ($regions) AND qty * $factor > $floor PROJECT id
```

- **Where it is kept.** A parameter is part of the schema: `PARAM` and `DROP PARAM` are schema statements, written in a transaction program or in the schema text of a schema write, and a schema revision holds every parameter as it holds every table. A schema with no parameter encodes and digests as it did before parameters existed. At most 256 in a schema.
- **Names and values.** A name is letters, digits and `_`, at most 64, as written after `$`. A value is a string in double quotes, `true`, `false`, `null`, a whole number (negative with a leading minus), a decimal written with a point, a list in parentheses, or `MAP` with quoted keys; lists and maps nest 8 deep and a value's text is at most 16 KiB.
- **Reading one.** `FROM schema:parameter` returns one row for each: `parameter`, `value` (the value itself), `value_type`, `value_text` (the value as a `PARAM` statement writes it), `description`, `statement` and `schema_revision`.
- **Using one.** In any query, a `$name` the request sends no value for takes the stored parameter of that name. A value the request sends wins for that query. The schema read is the one in force at the query's known cursor, so a query at an earlier cursor reads the value it had then; the known cursor itself is always the caller's. A stored value is type-checked where it is used exactly as a sent one is.
- **Lists.** After `IN`, a parameter that holds a list gives its members: `region IN ($regions)`. A list beside other values is flattened with them; 1 to 1,024 values result.
- **What a request may send.** A parameter of a query request holds any value: null, boolean, integer, unsigned, decimal, string, digest, a list or a map, nested at most 8 deep, within the request's 64 KiB of parameters. Before 2026-12-13 a request took only scalars and a flat list of numbers.

### Nearest neighbours

Added on 2026-12-05 ([journal](../../evidence/change-journals/gate-f/nearest-in-rrflowql-20261205.md)):

```text
FROM vector:<kind> AT VALID <time> KNOWN <cursor|HEAD> [WHERE <condition>]
NEAREST TO <$parameter|<kind>:<id>> [METRIC COSINE|DOT|EUCLIDEAN|MANHATTAN]
  [FUSE <field> MATCH [ALL|ANY] <"words"|$parameter> [RRF <k>]]
[PROJECT ...] LIMIT <k> [OFFSET <rows>]
```

- **What it returns.** The `k` vectors closest to the query vector among the
  rows WHERE admits at the read stamp, closest first, with ties broken by
  identity. Each row gains `_distance`, a decimal written with 17 digits after
  the point, and `_rank`, its 1-based place counting the skipped `OFFSET` rows.
- **The query vector.** A parameter holding a list of integer, unsigned or
  decimal numbers, or a stored vector of the same kind named by reference and
  read at the same stamp. A reference to a vector that is not current at the
  read is refused, not ignored.
- **Distances.** `COSINE` (the default) is `1 - cos`; `DOT` is the negated dot
  product, so smaller is closer for every metric; `EUCLIDEAN` and `MANHATTAN`
  are the usual distances. They are computed in 64-bit floating point from the
  stored 32-bit values. A sparse vector is measured as its dense form.
- **Refusals.** A query vector of the wrong length, a zero vector under
  `COSINE`, a stored multi-vector, a missing `LIMIT`, `ORDER BY`, a total,
  `GROUP BY`, a `MATCH` in WHERE or a `JOIN` alongside `NEAREST` are each refused.
  `NEAREST` takes only a `vector:` source.
- **Exact, not approximate.** The ranking measures every admitted vector. It
  does not use the HNSW index that the separate vector-search operation uses:
  rrflowQL does not depend on `rrflow-vector`, and an index path needs that
  dependency turned around first. Its cost grows with the admitted rows, within
  `max_input_rows`.
- **Authorization.** The public query operation also requires the
  vector-search grant for a query with `NEAREST`. A data policy with allowed
  fields must name `_distance`, because the ranking reads every admitted
  vector even when the distance is not projected.
- **Hybrid search.** `FUSE <field> MATCH <words>` ranks the same admitted
  vectors twice, by distance and by the BM25 score of the words a vector holds
  in `<field>`, and fuses the two lists by reciprocal rank: a row scores
  `1 / (k + rank)` in each list that holds it, and the sum orders the result,
  ties broken by identity. `k` is `RRF <k>`, from 1 to 10,000, and 60 when
  not written. The text MATCH ranks and admits nothing, so a vector the words
  miss still ranks by distance; a `MATCH` in WHERE, which filters, is refused
  beside `NEAREST`. Each kept row gains `_fused`, `_vector_rank`,
  `_text_rank` (null when the words miss it), and `_score`, `_matched_terms`,
  `_highlight` and `_highlight_offsets` when they match it. BM25 statistics
  come from every current vector of the kind, as for `MATCH`. A data policy
  with allowed fields must also name the fused field. The engine's retrieval
  and context paths fuse with the same formula (`rrflow_ql::reciprocal_rank`).
- **Not built.** Weighted fusion; fusing a record's words with the vectors
  whose subject it is; a distance threshold in WHERE; joins after a ranking;
  `NEAREST` in a live query; the late-interaction score of a multi-vector.

Exact record/relation ID equality and ordered ID intervals select complete
authenticated identity histories. A uniquely typed relation endpoint selects
its adjacency range and expands complete relation histories before temporal
filtering, preserving moves and retirement. These addressed paths capture
schema metadata without scanning the full source family. Their plan's source
cursor is the requested known prefix, a conservative freshness coordinate like
traversal, rather than the last mutation in an unrelated family. They do not
reuse a family index artifact. Other index/corpus paths retain their actual
family watermarks; MATCH still uses corpus-wide lexical statistics.

The combined `StampedQueryPipeline::run` used by the public query operation
charges schema/source capture and execution's semantic version/proof reads
against one `max_storage_keys` budget and reports their combined evidence.
Exhaustion is reported as resource exhaustion. Separately invoked bind and
execute operations retain their per-call budgets; their caller must compose
those operations explicitly. This semantic-read budget is not a process RSS
ceiling or a claim that unrelated control/index-catalogue work is metered by it.

## Verified implementation boundary

The focused query corpus commits records, relations, events, claims, series,
and geospatial values and proves equivalent results through rrflowMX and
rrflowKV. It covers valid-time exclusion, typed predicates, deterministic
bounded traversal, an exact event-cursor lookup, and rrflowKV close/reopen.
The secured server corpus exercises representative typed rows through the
public query operation.

That evidence proves query semantics, not final physical execution. Current
normal execution can reconstruct runtime state into materialized `QueryRow`
values and allocate new Arrow arrays before DataFusion. Graph, BM25, scalar,
and vector structures are not yet one atomically maintained set of bounded
native rrflowKV access paths. Gates C and E must establish those persistent
paths before Gate F replaces eager snapshots with stamped streams from the
hybrid rrflowKV segment layout.

The current index-catalogue behavior is described by the
[query index catalogue](index-catalogue.md), and the current join and bounded
mutation-program behavior is described by
[transactions and joins](transactions-and-joins.md). Current snapshot-diff
semantics are described by [live queries](live-query.md), and public
subscription delivery is described by the
[durable subscription reference](../protocol/subscriptions.md).
