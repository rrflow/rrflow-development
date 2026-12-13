//! Computed columns, function calls, comparisons of computed values, totals
//! over them, HAVING, LEFT JOIN and subqueries, each on the in-memory and the
//! persistent engine against values worked out from the same five orders.

use super::*;

/// One order: (id, customer, qty, price, discount, note).
type Order = (
    &'static str,
    Option<&'static str>,
    u64,
    i64,
    Option<i64>,
    Option<&'static str>,
);

const ORDERS: &[Order] = &[
    ("o1", Some("c1"), 2, 10, Some(3), Some("  Rush  ")),
    ("o2", Some("c1"), 1, 25, None, Some("gift")),
    // A refund: the price is negative.
    ("o3", Some("c2"), 5, -4, Some(0), None),
    ("o4", None, 3, 7, Some(1), Some("walk-in")),
    // Its customer was never recorded.
    ("o5", Some("c9"), 4, 2, None, Some("x")),
];

/// One customer: (id, name, tier).
const CUSTOMERS: &[(&str, &str, Option<&str>)] = &[
    ("c1", "Ada", Some("gold")),
    ("c2", "Bo", Some("silver")),
    ("c3", "Cy", None),
];

fn commit() -> RuntimeCommit {
    let mut registry = RuntimeSchemaRegistry::empty(1, "expression fixture");
    let optional = RuntimePropertySchema::optional;
    let required = RuntimePropertySchema::required;
    registry
        .define_record_table(
            RuntimeType::new("order").unwrap(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: BTreeMap::from([
                    ("customer".into(), optional(RuntimeValueType::String)),
                    ("qty".into(), required(RuntimeValueType::Unsigned)),
                    ("price".into(), required(RuntimeValueType::Integer)),
                    ("discount".into(), optional(RuntimeValueType::Integer)),
                    ("note".into(), optional(RuntimeValueType::String)),
                    ("rate".into(), required(RuntimeValueType::Decimal)),
                ]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    registry
        .define_record_table(
            RuntimeType::new("customer").unwrap(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: BTreeMap::from([
                    ("name".into(), required(RuntimeValueType::String)),
                    ("tier".into(), optional(RuntimeValueType::String)),
                ]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    let mut mutations = vec![RuntimeMutation::Schema { registry }];
    let mut record = |kind: &str, id: &str, properties: RuntimeProperties| {
        mutations.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new(kind, id).unwrap(),
                valid_from: 10,
                valid_to: None,
                properties,
            },
        });
    };
    for (id, customer, qty, price, discount, note) in ORDERS {
        let mut properties = RuntimeProperties::from([
            ("qty".into(), RuntimeValue::Unsigned(*qty)),
            ("price".into(), RuntimeValue::Integer(*price)),
            ("rate".into(), RuntimeValue::Decimal("1.5".into())),
        ]);
        if let Some(customer) = customer {
            properties.insert("customer".into(), value(customer));
        }
        if let Some(discount) = discount {
            properties.insert("discount".into(), RuntimeValue::Integer(*discount));
        }
        if let Some(note) = note {
            properties.insert("note".into(), value(note));
        }
        record("order", id, properties);
    }
    for (id, name, tier) in CUSTOMERS {
        let mut properties = RuntimeProperties::from([("name".into(), value(name))]);
        if let Some(tier) = tier {
            properties.insert("tier".into(), value(tier));
        }
        record("customer", id, properties);
    }
    RuntimeCommit {
        scope: ScopeId::new("instance:test").unwrap(),
        at: 100,
        actor: "agent:test".into(),
        expected_cursor: 0,
        mutations,
    }
}

fn engines() -> (RrflowMxStore, RrflowKvStore, tempfile::TempDir) {
    let memory = RrflowMxStore::new();
    memory.runtime().commit(&commit()).unwrap();
    let root = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(root.path()).unwrap();
    kv.runtime().commit(&commit()).unwrap();
    (memory, kv, root)
}

fn try_run<E: StorageEngine>(
    engine: &E,
    text: &str,
    parameters: &Parameters,
) -> Result<Vec<rrflow_ql::QueryRow>, Error> {
    let query = parse(text).map_err(|error| Error::Binding(error.to_string()))?;
    // What the engine echoes must read back as the same query.
    assert_eq!(
        parse(&query.canonical()).unwrap_or_else(|error| panic!("{}: {error}", query.canonical())),
        query,
        "{text}"
    );
    let read = engine
        .runtime()
        .read_stamp(&ScopeId::new("instance:test").unwrap())
        .unwrap();
    StampedQueryPipeline::new(engine, read)
        .unwrap()
        .run(&query, parameters, &ExecutionBudget::default())
        .map(|run| flattened_rows(&run.execution))
}

/// The rows a query returns, the same on both engines, as (column, value)
/// lists in row order.
fn rows(text: &str) -> Vec<Vec<(String, RuntimeValue)>> {
    let (memory, kv, _root) = engines();
    let run = |rows: Vec<rrflow_ql::QueryRow>| {
        rows.into_iter()
            .map(|row| row.values.into_iter().collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let expected = run(try_run(&memory, text, &Parameters::new())
        .unwrap_or_else(|error| panic!("{text}: {error}")));
    assert_eq!(
        run(try_run(&kv, text, &Parameters::new()).unwrap()),
        expected,
        "{text}"
    );
    expected
}

/// One column of a query's rows, in row order.
fn column(text: &str, name: &str) -> Vec<RuntimeValue> {
    rows(text)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .find(|(column, _)| column == name)
                .unwrap_or_else(|| panic!("{text}: no column {name}"))
                .1
        })
        .collect()
}

fn refusal(text: &str) -> String {
    let (memory, _kv, _root) = engines();
    try_run(&memory, text, &Parameters::new())
        .expect_err(text)
        .to_string()
}

fn order(clauses: &str) -> String {
    format!("FROM record:order AT VALID 100 KNOWN HEAD {clauses}")
}

fn int(value: i64) -> RuntimeValue {
    RuntimeValue::Integer(value)
}

fn unsigned(value: u64) -> RuntimeValue {
    RuntimeValue::Unsigned(value)
}

const NULL: RuntimeValue = RuntimeValue::Null;

#[test]
fn a_computed_column_is_exact_whole_number_arithmetic_with_null_passing_through() {
    // qty * price - discount, by hand: 17, null, -20, 20, null.
    assert_eq!(
        column(
            &order("PROJECT id, qty * price - discount AS due ORDER BY id"),
            "due"
        ),
        [int(17), NULL, int(-20), int(20), NULL]
    );
    // Precedence and parentheses: 2 + 3 * 4 = 14, (2 + 3) * 4 = 20.
    let text = order("WHERE id = \"o1\" PROJECT 2 + 3 * 4 AS loose, (2 + 3) * 4 AS tight, 7 / 2 AS half, 7 % 2 AS rest, -price AS owed, 10 - 2 - 3 AS chain, qty + 1 AS more, qty-1 AS fewer");
    assert_eq!(
        rows(&text),
        [vec![
            ("chain".to_owned(), int(5)),
            ("fewer".to_owned(), int(1)),
            ("half".to_owned(), unsigned(3)),
            ("loose".to_owned(), unsigned(14)),
            ("more".to_owned(), unsigned(3)),
            ("owed".to_owned(), int(-10)),
            ("rest".to_owned(), unsigned(1)),
            ("tight".to_owned(), unsigned(20)),
        ]]
    );
    // Integer division truncates toward zero, as PostgreSQL's does.
    assert_eq!(
        column(
            &order("WHERE id = \"o3\" PROJECT price / 3 AS third"),
            "third"
        ),
        [int(-1)]
    );
    // `*` keeps every stored field and adds the computed one.
    let all = rows(&order("WHERE id = \"o2\" PROJECT *, qty * price AS gross"));
    assert!(all[0].contains(&("gross".to_owned(), int(25))));
    assert!(all[0].contains(&("price".to_owned(), int(25))));
    assert!(all[0].iter().all(|(name, _)| !name.starts_with("__ql.")));
}

#[test]
fn arithmetic_that_cannot_be_exact_is_refused_and_names_its_row() {
    assert!(refusal(&order("PROJECT qty / (price - price) AS never"))
        .contains("division by zero (row "));
    assert!(
        refusal(&order("PROJECT price * 9223372036854775807 AS huge"))
            .contains("outside the integer range")
    );
    // An unsigned result cannot go below zero; subtraction is always an integer.
    assert_eq!(
        column(
            &order("WHERE id = \"o2\" PROJECT qty - 5 AS short"),
            "short"
        ),
        [int(-4)]
    );
    assert!(refusal(&order("PROJECT rate * 2 AS scaled"))
        .contains("arithmetic on decimal values is not built"));
    assert!(refusal(&order("PROJECT note + 1 AS odd"))
        .contains("arithmetic takes integer and unsigned values"));
    assert!(refusal(&order("PROJECT missing * 2 AS odd")).contains("\"missing\" is not present"));
    assert!(refusal(&order("PROJECT qty * 2")).contains("a computed column needs a name"));
    assert!(refusal(&order("PROJECT qty * 2 AS price")).contains("takes the name of a field"));
}

#[test]
fn the_language_functions_give_the_values_their_names_promise() {
    let text = order("WHERE id = \"o1\" PROJECT upper(note) AS up, lower(note) AS low, trim(note) AS tidy, length(note) AS size, length(trim(note)) AS tidy_size, concat(id, \"-\", qty, \"/\", discount) AS label, substring(trim(note), 2, 2) AS middle, replace(note, \" \", \"\") AS packed, starts_with(trim(note), \"Ru\") AS begins, ends_with(note, \"x\") AS ends, contains(note, \"us\") AS has, abs(0 - price) AS size_of, coalesce(discount, 0) AS off");
    assert_eq!(
        rows(&text),
        [vec![
            ("begins".to_owned(), RuntimeValue::Bool(true)),
            ("ends".to_owned(), RuntimeValue::Bool(false)),
            ("has".to_owned(), RuntimeValue::Bool(true)),
            ("label".to_owned(), value("o1-2/3")),
            ("low".to_owned(), value("  rush  ")),
            ("middle".to_owned(), value("us")),
            ("off".to_owned(), int(3)),
            ("packed".to_owned(), value("Rush")),
            ("size".to_owned(), unsigned(8)),
            ("size_of".to_owned(), int(10)),
            ("tidy".to_owned(), value("Rush")),
            ("tidy_size".to_owned(), unsigned(4)),
            ("up".to_owned(), value("  RUSH  ")),
        ]]
    );
    // A null argument gives null; concat skips it; coalesce looks past it.
    assert_eq!(
        column(&order("PROJECT id, upper(note) AS up ORDER BY id"), "up"),
        [
            value("  RUSH  "),
            value("GIFT"),
            NULL,
            value("WALK-IN"),
            value("X")
        ]
    );
    assert_eq!(
        column(
            &order("PROJECT id, concat(id, \":\", note) AS label, coalesce(discount, 0 - 1) AS off ORDER BY id LIMIT 3"),
            "label"
        ),
        [value("o1:  Rush  "), value("o2:gift"), value("o3:")]
    );
    assert!(refusal(&order("PROJECT sqrt(qty) AS root")).contains("unknown function \"sqrt\""));
    assert!(refusal(&order("PROJECT upper(qty) AS up")).contains("upper needs a string"));
    assert!(refusal(&order("PROJECT trim(note, id) AS up")).contains("trim takes 1 argument"));
    assert!(refusal(&order("PROJECT coalesce(note, qty) AS mixed"))
        .contains("coalesce needs arguments of one type"));
    assert!(refusal(&order("PROJECT 1 + sum(qty) AS more")).contains("SUM is a total"));
}

#[test]
fn a_computed_name_stands_wherever_a_field_does() {
    // WHERE, ORDER BY, both on the name; due = 17, null, -20, 20, null.
    assert_eq!(
        column(
            &order("WHERE due > 0 PROJECT id, qty * price - discount AS due ORDER BY due DESC"),
            "id"
        ),
        [value("o4"), value("o1")]
    );
    // Nulls order last ascending, as a stored field's do.
    assert_eq!(
        column(
            &order("PROJECT id, qty * price - discount AS due ORDER BY due ASC"),
            "id"
        ),
        [
            value("o3"),
            value("o1"),
            value("o4"),
            value("o2"),
            value("o5")
        ]
    );
    // GROUP BY the name. qty % 2 is 0, 1, 1, 1, 0; gross is 20, 25, -20, 21, 8.
    assert_eq!(
        rows(&order(
            "PROJECT qty % 2 AS odd, COUNT(*), SUM(qty * price) AS gross GROUP BY odd ORDER BY odd",
        )),
        [
            vec![
                ("count".to_owned(), unsigned(2)),
                ("gross".to_owned(), int(28)),
                ("odd".to_owned(), unsigned(0)),
            ],
            vec![
                ("count".to_owned(), unsigned(3)),
                ("gross".to_owned(), int(26)),
                ("odd".to_owned(), unsigned(1)),
            ],
        ]
    );
    // A plain field under another name.
    assert_eq!(
        rows(&order("WHERE id = \"o5\" PROJECT note AS remark, id")),
        [vec![
            ("id".to_owned(), value("o5")),
            ("remark".to_owned(), value("x")),
        ]]
    );
}

#[test]
fn grouping_and_totals_take_computed_values() {
    // gross = qty * price: 20, 25, -20, 21, 8. By customer: c1 45, c2 -20, c9 8, null 21.
    let text = order("PROJECT customer, SUM(qty * price) AS gross, MAX(qty * price - coalesce(discount, 0)) AS best, COUNT(*) GROUP BY customer ORDER BY customer");
    assert_eq!(
        rows(&text),
        [
            vec![
                ("best".to_owned(), int(25)),
                ("count".to_owned(), unsigned(2)),
                ("customer".to_owned(), value("c1")),
                ("gross".to_owned(), int(45)),
            ],
            vec![
                ("best".to_owned(), int(-20)),
                ("count".to_owned(), unsigned(1)),
                ("customer".to_owned(), value("c2")),
                ("gross".to_owned(), int(-20)),
            ],
            vec![
                ("best".to_owned(), int(8)),
                ("count".to_owned(), unsigned(1)),
                ("customer".to_owned(), value("c9")),
                ("gross".to_owned(), int(8)),
            ],
            vec![
                ("best".to_owned(), int(20)),
                ("count".to_owned(), unsigned(1)),
                ("customer".to_owned(), NULL),
                ("gross".to_owned(), int(21)),
            ],
        ]
    );
    let text = order("PROJECT upper(coalesce(customer, \"none\")) AS who, SUM(qty) AS units GROUP BY who ORDER BY units DESC, who");
    assert_eq!(
        rows(&text),
        [
            vec![
                ("units".to_owned(), unsigned(5)),
                ("who".to_owned(), value("C2"))
            ],
            vec![
                ("units".to_owned(), unsigned(4)),
                ("who".to_owned(), value("C9"))
            ],
            vec![
                ("units".to_owned(), unsigned(3)),
                ("who".to_owned(), value("C1"))
            ],
            vec![
                ("units".to_owned(), unsigned(3)),
                ("who".to_owned(), value("NONE"))
            ],
        ]
    );
    assert!(refusal(&order("PROJECT SUM(qty * price)")).contains("needs a name"));
    assert!(refusal(&order("PROJECT SUM(upper(note)) AS odd")).contains("SUM AS odd"));
}

#[test]
fn where_compares_computed_values_and_null_is_unknown() {
    // qty * price > 20: o2 (25), o4 (21).
    assert_eq!(
        column(
            &order("WHERE qty * price > 20 PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o2"), value("o4")]
    );
    // Field against field, and an expression on the right.
    assert_eq!(
        column(&order("WHERE price < qty PROJECT id ORDER BY id"), "id"),
        [value("o3"), value("o5")]
    );
    assert_eq!(
        column(
            &order("WHERE 10 >= price + discount PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o3"), value("o4")]
    );
    // discount is null for o2 and o5: the test is unknown for them, and NOT
    // of unknown is still unknown, so neither side of it returns them.
    assert_eq!(
        column(
            &order("WHERE discount + 0 >= 1 PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o1"), value("o4")]
    );
    assert_eq!(
        column(
            &order("WHERE NOT discount + 0 >= 1 PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o3")]
    );
    // Mixed with plain comparisons, OR and parentheses that open a value.
    assert_eq!(
        column(
            &order("WHERE (qty + 1) * 2 > 8 AND (customer = \"c2\" OR lower(trim(note)) = \"walk-in\" OR length(note) = 1) PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o3"), value("o5")]
    );
    // A decimal compares by value with a whole number.
    assert_eq!(
        column(
            &order("WHERE rate < qty AND 1 < rate PROJECT id ORDER BY id LIMIT 2"),
            "id"
        ),
        [value("o1"), value("o3")]
    );
    // A function that answers yes or no stands alone as a condition, and
    // means the same as comparing it with true; null is unknown here too.
    assert_eq!(
        column(
            &order("WHERE starts_with(note, \"g\") OR (contains(note, \"walk\") AND qty > 2) PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o2"), value("o4")]
    );
    assert_eq!(
        column(
            &order("WHERE NOT contains(note, \"i\") PROJECT id ORDER BY id"),
            "id"
        ),
        [value("o1"), value("o5")]
    );
    assert_eq!(
        parse(&order("WHERE contains(note, \"i\") PROJECT id")).unwrap(),
        parse(&order("WHERE contains(note, \"i\") = true PROJECT id")).unwrap()
    );
    // A lone value is written back alone, so it keeps its meaning.
    assert!(parse(&order(
        "WHERE contains(note, \"i\") = true AND qty > 1 PROJECT id"
    ))
    .unwrap()
    .canonical()
    .contains("WHERE qty > 1 AND contains(note, \"i\") PROJECT"));
    assert!(refusal(&order("WHERE upper(note) PROJECT id")).contains("is not compared with"));
    assert!(refusal(&order("WHERE note > qty PROJECT id")).contains("is not compared with"));
    assert!(refusal(&order("WHERE qty + 1 MATCH \"x\" PROJECT id")).contains("MATCH takes a field"));
}

#[test]
fn having_keeps_groups_before_order_offset_and_limit() {
    // Units by customer: c1 3, c2 5, c9 4, null 3. Orders: c1 2, others 1.
    let base = "PROJECT customer, SUM(qty) AS units, COUNT(*) AS orders, AVG(price) AS mean GROUP BY customer";
    assert_eq!(
        column(
            &order(&format!("{base} HAVING units > 3 ORDER BY units DESC")),
            "customer"
        ),
        [value("c2"), value("c9")]
    );
    assert_eq!(
        column(
            &order(&format!(
                "{base} HAVING orders = 1 AND units + orders < 6 ORDER BY customer"
            )),
            "customer"
        ),
        [value("c9"), NULL]
    );
    // LIMIT and OFFSET count the groups HAVING kept, not the ones it removed.
    assert_eq!(
        column(
            &order(&format!(
                "{base} HAVING units >= 3 ORDER BY units DESC, customer LIMIT 2 OFFSET 1"
            )),
            "customer"
        ),
        [value("c9"), value("c1")]
    );
    // A key, IN, NOT, and an average (a decimal) against a whole number.
    assert_eq!(
        column(
            &order(&format!("{base} HAVING customer IN (\"c1\", \"c9\", null) AND NOT units = 4 ORDER BY customer")),
            "customer"
        ),
        [value("c1"), NULL]
    );
    // Means: c1 17.5, c2 -4, c9 2, null 7.
    assert_eq!(
        column(
            &order(&format!("{base} HAVING mean > 2 ORDER BY customer")),
            "customer"
        ),
        [value("c1"), NULL]
    );
    // With totals and no GROUP BY there is one row, kept or not.
    assert_eq!(
        column(&order("PROJECT COUNT(*) HAVING count > 4"), "count"),
        [unsigned(5)]
    );
    assert!(rows(&order("PROJECT COUNT(*) HAVING count > 5")).is_empty());
    assert!(refusal(&order("PROJECT id HAVING id = \"o1\"")).contains("HAVING keeps groups"));
    assert!(refusal(&order(&format!("{base} HAVING qty > 1")))
        .contains("names neither a GROUP BY key nor a total"));
}

#[test]
fn a_left_join_keeps_every_left_row_with_null_in_the_right_fields() {
    let join = |kind: &str, clauses: &str| {
        format!(
            "FROM record:order {kind} record:customer ON customer = id AT VALID 100 KNOWN HEAD {clauses}"
        )
    };
    // Inner: only orders whose customer exists.
    assert_eq!(
        column(
            &join("JOIN", "PROJECT left.id, right.name ORDER BY left.id"),
            "left.id"
        ),
        [value("o1"), value("o2"), value("o3")]
    );
    // Left: o4 has no customer and o5 names one that does not exist.
    assert_eq!(
        rows(&join(
            "LEFT JOIN",
            "PROJECT left.id, right.name, right.tier ORDER BY left.id"
        )),
        [
            vec![
                ("left.id".to_owned(), value("o1")),
                ("right.name".to_owned(), value("Ada")),
                ("right.tier".to_owned(), value("gold")),
            ],
            vec![
                ("left.id".to_owned(), value("o2")),
                ("right.name".to_owned(), value("Ada")),
                ("right.tier".to_owned(), value("gold")),
            ],
            vec![
                ("left.id".to_owned(), value("o3")),
                ("right.name".to_owned(), value("Bo")),
                ("right.tier".to_owned(), value("silver")),
            ],
            vec![
                ("left.id".to_owned(), value("o4")),
                ("right.name".to_owned(), NULL),
                ("right.tier".to_owned(), NULL),
            ],
            vec![
                ("left.id".to_owned(), value("o5")),
                ("right.name".to_owned(), NULL),
                ("right.tier".to_owned(), NULL),
            ],
        ]
    );
    // The anti-join: left rows with no pair.
    assert_eq!(
        column(
            &join(
                "LEFT JOIN",
                "WHERE right.id = null PROJECT left.id ORDER BY left.id"
            ),
            "left.id"
        ),
        [value("o4"), value("o5")]
    );
    // Computed values and totals read both sides.
    assert_eq!(
        rows(&join(
            "LEFT JOIN",
            "PROJECT coalesce(right.name, \"unknown\") AS who, SUM(left.qty * left.price) AS gross GROUP BY who HAVING gross > 0 ORDER BY who"
        )),
        [
            vec![("gross".to_owned(), int(45)), ("who".to_owned(), value("Ada"))],
            vec![("gross".to_owned(), int(29)), ("who".to_owned(), value("unknown"))],
        ]
    );
    // The other direction: customers and their orders; Cy has none.
    assert_eq!(
        column(
            "FROM record:customer LEFT JOIN record:order ON id = customer AT VALID 100 KNOWN HEAD PROJECT left.name, COUNT(right.id) AS orders GROUP BY left.name ORDER BY left.name",
            "orders"
        ),
        [unsigned(2), unsigned(1), unsigned(0)]
    );
}

#[test]
fn a_subquery_is_run_first_and_its_values_take_its_place() {
    let gold = "FROM record:customer AT VALID 100 KNOWN HEAD WHERE tier = \"gold\" PROJECT id";
    assert_eq!(
        column(
            &order(&format!(
                "WHERE customer IN ({gold}) PROJECT id ORDER BY id"
            )),
            "id"
        ),
        [value("o1"), value("o2")]
    );
    // NOT IN keeps a null customer, as a list after NOT IN does.
    assert_eq!(
        column(
            &order(&format!(
                "WHERE customer NOT IN ({gold}) PROJECT id ORDER BY id"
            )),
            "id"
        ),
        [value("o3"), value("o4"), value("o5")]
    );
    // A subquery that returns nothing: nothing is IN it, everything is NOT IN it.
    let nobody =
        "FROM record:customer AT VALID 100 KNOWN HEAD WHERE tier = \"platinum\" PROJECT id";
    assert!(rows(&order(&format!("WHERE customer IN ({nobody}) PROJECT id"))).is_empty());
    assert_eq!(
        rows(&order(&format!(
            "WHERE customer NOT IN ({nobody}) PROJECT id"
        )))
        .len(),
        5
    );
    // As a value: orders priced above the lowest positive price.
    let floor =
        "FROM record:order AT VALID 100 KNOWN HEAD WHERE price > 0 PROJECT MIN(price) AS floor";
    assert_eq!(
        column(
            &order(&format!("WHERE price > ({floor}) PROJECT id ORDER BY id")),
            "id"
        ),
        [value("o1"), value("o2"), value("o4")]
    );
    // In a computed column, and SELECT spells the same subquery.
    assert_eq!(
        column(
            &order("WHERE id = \"o2\" PROJECT price - (SELECT MAX(price) AS top FROM record:order AT VALID 100 KNOWN HEAD) AS below"),
            "below"
        ),
        [int(0)]
    );
    // One GROUP BY key is a column of distinct values; nested once more.
    let buyers = "FROM record:order AT VALID 100 KNOWN HEAD WHERE qty > 1 PROJECT customer GROUP BY customer";
    assert_eq!(
        column(
            &format!("FROM record:customer AT VALID 100 KNOWN HEAD WHERE id IN ({buyers}) PROJECT name ORDER BY name"),
            "name"
        ),
        [value("Ada"), value("Bo")]
    );
    let nested = format!("FROM record:customer AT VALID 100 KNOWN HEAD WHERE id IN (FROM record:order AT VALID 100 KNOWN HEAD WHERE price > ({floor}) PROJECT customer GROUP BY customer) PROJECT name ORDER BY name");
    assert_eq!(column(&nested, "name"), [value("Ada")]);
    // HAVING takes one too.
    assert_eq!(
        column(
            &order(&format!("PROJECT customer, SUM(qty) AS units GROUP BY customer HAVING units > ({floor}) ORDER BY customer")),
            "customer"
        ),
        [value("c1"), value("c2"), value("c9"), NULL]
    );
    assert!(refusal(&order(
        "WHERE price > (FROM record:order AT VALID 100 KNOWN HEAD PROJECT price) PROJECT id"
    ))
    .contains("returned 5 rows; it must return at most one"));
    assert!(refusal(&order(
        "WHERE customer IN (FROM record:customer AT VALID 100 KNOWN HEAD PROJECT id, name) PROJECT id"
    ))
    .contains("a subquery returns one column"));
    assert!(refusal(&order(
        "WHERE customer IN (FROM record:customer AT VALID 100 KNOWN HEAD PROJECT id EXPLAIN CONTRACT) PROJECT id"
    ))
    .contains("does not take EXPLAIN"));
}

#[test]
fn a_subquery_is_refused_where_no_pipeline_runs_it() {
    let (memory, _kv, _root) = engines();
    let text = order(
        "WHERE customer IN (FROM record:customer AT VALID 100 KNOWN HEAD PROJECT id) PROJECT id",
    );
    let catalog = Catalog::capture_for_sources(
        &memory,
        &ScopeId::new("instance:test").unwrap(),
        &[Source::Record {
            kind: RuntimeType::new("order").unwrap(),
        }],
        read_budget(),
    )
    .unwrap();
    let error = bind(&parse(&text).unwrap(), &Parameters::new(), &catalog).unwrap_err();
    assert!(
        error.to_string().contains("run by the query pipeline"),
        "{error}"
    );
}

#[test]
fn comments_are_skipped_and_parameters_enter_expressions() {
    let text = "-- what each order is worth\nFROM record:order /* the five orders */ AT VALID 100 KNOWN HEAD\nWHERE qty * price > $floor -- above the floor\nPROJECT id, qty * $factor AS scaled ORDER BY id";
    let (memory, kv, _root) = engines();
    let parameters = Parameters::from([
        ("floor".to_owned(), int(20)),
        ("factor".to_owned(), int(-2)),
    ]);
    let scaled = |rows: Vec<rrflow_ql::QueryRow>| {
        rows.into_iter()
            .map(|row| (row.values["id"].clone(), row.values["scaled"].clone()))
            .collect::<Vec<_>>()
    };
    let expected = vec![(value("o2"), int(-2)), (value("o4"), int(-6))];
    assert_eq!(
        scaled(try_run(&memory, text, &parameters).unwrap()),
        expected
    );
    assert_eq!(scaled(try_run(&kv, text, &parameters).unwrap()), expected);
    assert!(
        parse("FROM record:order /* never closed AT VALID 1 KNOWN HEAD")
            .unwrap_err()
            .to_string()
            .contains("unterminated comment")
    );
    // `--` inside a word is part of the word, not a comment.
    assert!(parse(
        "FROM traverse:knows START person:a--b DIRECTION OUTGOING DEPTH 1 AT VALID 1 KNOWN HEAD"
    )
    .is_ok());
}

#[test]
fn a_plan_names_what_it_computes_and_reads_its_source() {
    let (memory, _kv, _root) = engines();
    let read = memory
        .runtime()
        .read_stamp(&ScopeId::new("instance:test").unwrap())
        .unwrap();
    let run = StampedQueryPipeline::new(&memory, read)
        .unwrap()
        .run(
            &parse(&order(
                "WHERE qty * price > 20 PROJECT customer, SUM(qty * 2) AS doubled GROUP BY customer HAVING doubled > 2",
            ))
            .unwrap(),
            &Parameters::new(),
            &ExecutionBudget::default(),
        )
        .unwrap();
    let operators = serde_json::to_string(&run.plan.logical.operators).unwrap();
    assert!(
        operators.contains("\"operator\":\"compute\""),
        "{operators}"
    );
    assert!(operators.contains("\"operator\":\"having\""), "{operators}");
    assert!(operators.contains("__ql.total.0") && operators.contains("__ql.test.0"));
    assert!(run.bound.index_candidates.is_empty() && run.bound.commit_indexes.is_empty());
    // A plain query's plan holds neither operator, so its digest is unchanged.
    let plain = StampedQueryPipeline::new(
        &memory,
        memory
            .runtime()
            .read_stamp(&ScopeId::new("instance:test").unwrap())
            .unwrap(),
    )
    .unwrap()
    .run(
        &parse(&order("WHERE qty > 1 PROJECT id")).unwrap(),
        &Parameters::new(),
        &ExecutionBudget::default(),
    )
    .unwrap();
    let operators = serde_json::to_string(&plain.plan.logical.operators).unwrap();
    assert!(!operators.contains("compute") && !operators.contains("having"));
}
