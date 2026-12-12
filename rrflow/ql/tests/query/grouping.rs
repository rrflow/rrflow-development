//! GROUP BY and totals, each checked against a plain Rust reference over the
//! same committed sales, on the in-memory and the persistent engine.

use super::*;

/// One sale: its id and the properties a reference evaluates.
struct Sale {
    id: &'static str,
    region: Option<&'static str>,
    /// Signed: a return is negative.
    units: Option<i64>,
    qty: u64,
}

const SALES: &[Sale] = &[
    Sale {
        id: "s01",
        region: Some("north"),
        units: Some(4),
        qty: 2,
    },
    Sale {
        id: "s02",
        region: Some("south"),
        units: Some(-3),
        qty: 1,
    },
    Sale {
        id: "s03",
        region: Some("north"),
        units: None,
        qty: 5,
    },
    Sale {
        id: "s04",
        region: None,
        units: Some(7),
        qty: 3,
    },
    Sale {
        id: "s05",
        region: Some("east"),
        units: Some(1),
        qty: 9,
    },
    Sale {
        id: "s06",
        region: Some("north"),
        units: Some(-6),
        qty: 4,
    },
    Sale {
        id: "s07",
        region: Some("south"),
        units: Some(2),
        qty: 6,
    },
    Sale {
        id: "s08",
        region: None,
        units: None,
        qty: 1,
    },
    Sale {
        id: "s09",
        region: Some("east"),
        units: Some(10),
        qty: 2,
    },
    Sale {
        id: "s10",
        region: Some("north"),
        units: Some(3),
        qty: 7,
    },
    // Two values whose sum leaves i64: SUM widens instead of wrapping.
    Sale {
        id: "s11",
        region: Some("big"),
        units: Some(i64::MAX),
        qty: u64::MAX,
    },
    Sale {
        id: "s12",
        region: Some("big"),
        units: Some(i64::MAX),
        qty: 1,
    },
];

fn sale_commit() -> RuntimeCommit {
    let mut registry = RuntimeSchemaRegistry::empty(1, "grouping fixture");
    registry
        .define_record_table(
            RuntimeType::new("sale").unwrap(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: BTreeMap::from([
                    (
                        "region".into(),
                        RuntimePropertySchema::optional(RuntimeValueType::String),
                    ),
                    (
                        "units".into(),
                        RuntimePropertySchema::optional(RuntimeValueType::Integer),
                    ),
                    (
                        "qty".into(),
                        RuntimePropertySchema::required(RuntimeValueType::Unsigned),
                    ),
                    (
                        "price".into(),
                        RuntimePropertySchema::required(RuntimeValueType::Decimal),
                    ),
                ]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    let mut mutations = vec![RuntimeMutation::Schema { registry }];
    for sale in SALES {
        let mut properties = RuntimeProperties::new();
        properties.insert("qty".into(), RuntimeValue::Unsigned(sale.qty));
        properties.insert("price".into(), RuntimeValue::Decimal("2.50".into()));
        if let Some(region) = sale.region {
            properties.insert("region".into(), value(region));
        }
        if let Some(units) = sale.units {
            properties.insert("units".into(), RuntimeValue::Integer(units));
        }
        mutations.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new("sale", sale.id).unwrap(),
                valid_from: 10,
                valid_to: None,
                properties,
            },
        });
    }
    RuntimeCommit {
        scope: ScopeId::new("instance:test").unwrap(),
        at: 100,
        actor: "agent:test".into(),
        expected_cursor: 0,
        mutations,
    }
}

fn sale_catalog<E: StorageEngine>(engine: &E) -> Catalog {
    Catalog::capture_for_sources(
        engine,
        &ScopeId::new("instance:test").unwrap(),
        &[Source::Record {
            kind: RuntimeType::new("sale").unwrap(),
        }],
        read_budget(),
    )
    .unwrap()
}

fn text(clauses: &str) -> String {
    format!("FROM record:sale AT VALID 100 KNOWN HEAD {clauses}")
}

fn run<E: StorageEngine>(engine: &E, clauses: &str) -> Vec<rrflow_ql::QueryRow> {
    let text = text(clauses);
    let query = parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
    let bound = bind(&query, &Parameters::new(), &sale_catalog(engine))
        .unwrap_or_else(|error| panic!("{text}: {error}"));
    flattened_rows(&execute(engine, &plan(&bound).unwrap(), &ExecutionBudget::default()).unwrap())
}

/// Both engines, holding the same committed sales.
fn engines() -> (RrflowMxStore, RrflowKvStore, tempfile::TempDir) {
    let memory = RrflowMxStore::new();
    memory.runtime().commit(&sale_commit()).unwrap();
    let root = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(root.path()).unwrap();
    kv.runtime().commit(&sale_commit()).unwrap();
    (memory, kv, root)
}

fn group_identity(region: Option<&str>) -> String {
    match region {
        Some(region) => {
            format!("aggregate:group:{{\"type\"%3A\"string\",\"value\"%3A\"{region}\"}}")
        }
        None => "aggregate:group:{\"type\"%3A\"null\"}".into(),
    }
}

fn exact_sum(values: impl Iterator<Item = i128>, unsigned: bool) -> RuntimeValue {
    let values = values.collect::<Vec<_>>();
    if values.is_empty() {
        return RuntimeValue::Null;
    }
    let total = values.iter().sum::<i128>();
    if unsigned {
        u64::try_from(total).map_or_else(
            |_| RuntimeValue::Decimal(total.to_string()),
            RuntimeValue::Unsigned,
        )
    } else {
        i64::try_from(total).map_or_else(
            |_| RuntimeValue::Decimal(total.to_string()),
            RuntimeValue::Integer,
        )
    }
}

/// The reference group of `region`: its keys and totals as rrflowQL names them.
fn reference_group(region: Option<&str>) -> rrflow_ql::QueryRow {
    let sales = SALES
        .iter()
        .filter(|sale| sale.region == region)
        .collect::<Vec<_>>();
    let units = sales
        .iter()
        .filter_map(|sale| sale.units)
        .collect::<Vec<_>>();
    let avg = if units.is_empty() {
        RuntimeValue::Null
    } else {
        // Every fixture group divides to at most twelve places, or is checked by hand.
        let total = units.iter().map(|value| i128::from(*value)).sum::<i128>();
        let scaled = total * 1_000_000_000_000 / i128::try_from(units.len()).unwrap();
        let sign = if scaled < 0 { "-" } else { "" };
        let magnitude = scaled.unsigned_abs();
        RuntimeValue::Decimal(format!(
            "{sign}{}.{:012}",
            magnitude / 1_000_000_000_000,
            magnitude % 1_000_000_000_000
        ))
    };
    rrflow_ql::QueryRow {
        identity: group_identity(region),
        values: BTreeMap::from([
            ("region".into(), region.map_or(RuntimeValue::Null, value)),
            ("count".into(), RuntimeValue::Unsigned(sales.len() as u64)),
            (
                "count_units".into(),
                RuntimeValue::Unsigned(units.len() as u64),
            ),
            (
                "sum_units".into(),
                exact_sum(units.iter().map(|value| i128::from(*value)), false),
            ),
            (
                "min_units".into(),
                units
                    .iter()
                    .min()
                    .map_or(RuntimeValue::Null, |value| RuntimeValue::Integer(*value)),
            ),
            (
                "max_units".into(),
                units
                    .iter()
                    .max()
                    .map_or(RuntimeValue::Null, |value| RuntimeValue::Integer(*value)),
            ),
            ("avg_units".into(), avg),
            (
                "total_qty".into(),
                exact_sum(sales.iter().map(|sale| i128::from(sale.qty)), true),
            ),
        ]),
    }
}

const TOTALS: &str = "PROJECT region, COUNT(*), COUNT(units), SUM(units), MIN(units), MAX(units), AVG(units), SUM(qty) AS total_qty GROUP BY region";

#[test]
fn grouped_totals_match_a_plain_reference_on_every_engine() {
    let (memory, kv, _root) = engines();
    // Groups in key order, the null group last.
    let regions = [
        Some("big"),
        Some("east"),
        Some("north"),
        Some("south"),
        None,
    ];
    let expected = regions
        .iter()
        .map(|region| reference_group(*region))
        .collect::<Vec<_>>();
    let rows = run(&memory, TOTALS);
    assert_eq!(rows, expected);
    assert_eq!(run(&kv, TOTALS), rows);

    // The sums that leave their field's type come back as exact decimals.
    let big = &rows[0].values;
    assert_eq!(
        big["sum_units"],
        RuntimeValue::Decimal("18446744073709551614".into())
    );
    assert_eq!(
        big["total_qty"],
        RuntimeValue::Decimal("18446744073709551616".into())
    );
    assert_eq!(
        big["avg_units"],
        RuntimeValue::Decimal(format!("{}.000000000000", i64::MAX))
    );
    // north: 4, -6, 3 over three values; the null unit is not counted.
    assert_eq!(
        rows[2].values["avg_units"],
        RuntimeValue::Decimal("0.333333333333".into())
    );
    assert_eq!(rows[2].values["count"], RuntimeValue::Unsigned(4));
    assert_eq!(rows[2].values["count_units"], RuntimeValue::Unsigned(3));
    // The null group holds one sale with no units: its unit totals are null.
    assert_eq!(rows[4].values["sum_units"], RuntimeValue::Integer(7));

    // WHERE narrows the rows before they are grouped.
    let narrowed = run(&memory, &format!("WHERE qty < 5 {TOTALS}"));
    assert_eq!(narrowed.len(), 5);
    assert_eq!(narrowed[2].values["count"], RuntimeValue::Unsigned(2));
    assert_eq!(narrowed[2].values["sum_units"], RuntimeValue::Integer(-2));
    assert_eq!(run(&kv, &format!("WHERE qty < 5 {TOTALS}")), narrowed);

    // Keys alone: one row per distinct value.
    let distinct = run(&memory, "PROJECT region GROUP BY region");
    assert_eq!(distinct.len(), 5);
    assert!(distinct.iter().all(|row| row.values.len() == 1));
}

#[test]
fn grouped_rows_order_by_a_total_then_by_their_keys_and_page() {
    let (memory, kv, _root) = engines();
    let clauses = "WHERE region != \"big\" PROJECT region, SUM(qty) AS total_qty, COUNT(*) GROUP BY region ORDER BY total_qty DESC";
    let ordered = run(&memory, clauses)
        .iter()
        .map(|row| {
            (
                row.values["region"].clone(),
                row.values["total_qty"].clone(),
            )
        })
        .collect::<Vec<_>>();
    // north 18, east 11, south 7, then the null group's 4: rrflowQL's `!=`
    // is two-valued, so a missing region is not "big".
    assert_eq!(
        ordered,
        vec![
            (value("north"), RuntimeValue::Unsigned(18)),
            (value("east"), RuntimeValue::Unsigned(11)),
            (value("south"), RuntimeValue::Unsigned(7)),
            (RuntimeValue::Null, RuntimeValue::Unsigned(4)),
        ]
    );
    // Equal counts fall back to the keys: east, south and the null group hold two.
    let by_count = run(
        &memory,
        "PROJECT region, COUNT(*) GROUP BY region ORDER BY count ASC LIMIT 2 OFFSET 1",
    );
    assert_eq!(
        by_count
            .iter()
            .map(|row| row.values["region"].clone())
            .collect::<Vec<_>>(),
        vec![value("east"), value("south")]
    );
    assert_eq!(run(&kv, clauses), run(&memory, clauses));
    let bound = bind(
        &parse(&text(clauses)).unwrap(),
        &Parameters::new(),
        &sale_catalog(&memory),
    )
    .unwrap();
    assert_eq!(
        plan(&bound)
            .unwrap()
            .explanation
            .contract
            .deterministic_order,
        "total_qty DESC NULLS FIRST, group_keys_ascending"
    );
}

#[test]
fn totals_without_groups_return_one_row_even_when_nothing_is_admitted() {
    let (memory, kv, _root) = engines();
    for engine_rows in [
        run(
            &memory,
            "PROJECT COUNT(*), SUM(qty) AS total, MIN(region), MAX(units)",
        ),
        run(
            &kv,
            "PROJECT COUNT(*), SUM(qty) AS total, MIN(region), MAX(units)",
        ),
    ] {
        assert_eq!(engine_rows.len(), 1);
        assert_eq!(engine_rows[0].identity, "aggregate:all");
        assert_eq!(engine_rows[0].values["count"], RuntimeValue::Unsigned(12));
        assert_eq!(engine_rows[0].values["min_region"], value("big"));
        assert_eq!(
            engine_rows[0].values["max_units"],
            RuntimeValue::Integer(i64::MAX)
        );
    }
    let empty = run(
        &memory,
        "WHERE region = \"nowhere\" PROJECT COUNT(*), SUM(units), AVG(units), MIN(region)",
    );
    assert_eq!(
        empty,
        vec![rrflow_ql::QueryRow {
            identity: "aggregate:all".into(),
            values: BTreeMap::from([
                ("count".into(), RuntimeValue::Unsigned(0)),
                ("sum_units".into(), RuntimeValue::Null),
                ("avg_units".into(), RuntimeValue::Null),
                ("min_region".into(), RuntimeValue::Null),
            ]),
        }]
    );
}

#[test]
fn grouping_refuses_what_it_cannot_answer_exactly() {
    let (memory, _kv, _root) = engines();
    for (clauses, message) in [
        ("PROJECT region, SUM(qty)", "must be a GROUP BY key"),
        ("PROJECT SUM(qty) GROUP BY region", "every GROUP BY key"),
        (
            "PROJECT region, qty, COUNT(*) GROUP BY region",
            "every GROUP BY key",
        ),
        ("PROJECT * GROUP BY region", "names its keys"),
        ("PROJECT SUM(*)", "SUM(*) is not defined"),
        ("PROJECT COUNT(*), COUNT(*)", "names \"count\" twice"),
        (
            "PROJECT region, COUNT(*) AS region GROUP BY region",
            "twice",
        ),
        ("PROJECT SUM(qty) ORDER BY sum_qty", "one row"),
        ("PROJECT COUNT(*) LIMIT 1", "one row"),
        (
            "PROJECT region, AVG(qty) GROUP BY region ORDER BY avg_qty",
            "AVG",
        ),
        (
            "PROJECT region, COUNT(*) GROUP BY region ORDER BY qty",
            "neither",
        ),
        ("WHERE region MATCH \"north\" PROJECT SUM(qty)", "MATCH"),
        (
            "PROJECT region, COUNT(*) GROUP BY region GROUP BY region",
            "duplicate GROUP BY",
        ),
    ] {
        let error = parse(&text(clauses)).expect_err(clauses).to_string();
        assert!(error.contains(message), "{clauses}: {error}");
    }
    let catalog = sale_catalog(&memory);
    for (clauses, message) in [
        ("PROJECT SUM(region)", "not defined"),
        ("PROJECT AVG(price)", "not defined"),
        ("PROJECT MIN(price)", "not defined"),
        ("PROJECT SUM(missing)", "not present"),
        ("PROJECT missing GROUP BY missing", "not present"),
        (
            "PROJECT price, COUNT(*) GROUP BY price ORDER BY price",
            "ORDER BY",
        ),
    ] {
        let error = bind(
            &parse(&text(clauses)).unwrap(),
            &Parameters::new(),
            &catalog,
        )
        .expect_err(clauses);
        assert!(
            matches!(&error, Error::Binding(message_text) if message_text.contains(message)),
            "{clauses}: {error}"
        );
    }
}

/// The ids of the sales a filter on `units` admits, from the rows a query returns.
fn admitted_ids(rows: &[rrflow_ql::QueryRow]) -> Vec<String> {
    let mut ids = rows
        .iter()
        .map(|row| match &row.values["id"] {
            RuntimeValue::String(id) => id.clone(),
            other => panic!("id is a string, got {other:?}"),
        })
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

/// The same filter in plain Rust over the same sales.
fn reference_ids(admit: impl Fn(i64) -> bool) -> Vec<String> {
    SALES
        .iter()
        .filter(|sale| sale.units.is_some_and(&admit))
        .map(|sale| sale.id.to_owned())
        .collect()
}

#[test]
fn a_whole_number_literal_filters_an_integer_field_and_may_be_negative() {
    let (memory, kv, _root) = engines();
    type Admit = fn(i64) -> bool;
    let cases: [(&str, Admit); 6] = [
        ("WHERE units > 2 PROJECT id, units", |units| units > 2),
        ("WHERE units > -5 PROJECT id, units", |units| units > -5),
        ("WHERE units = -3 PROJECT id, units", |units| units == -3),
        ("WHERE units < 0 PROJECT id, units", |units| units < 0),
        ("WHERE units IN (-3, 4) PROJECT id, units", |units| {
            units == -3 || units == 4
        }),
        ("WHERE units <= -6 PROJECT id, units", |units| units <= -6),
    ];
    for (clauses, admit) in cases {
        let expected = reference_ids(admit);
        assert!(!expected.is_empty(), "{clauses} admits something");
        assert_eq!(admitted_ids(&run(&memory, clauses)), expected, "{clauses}");
        assert_eq!(admitted_ids(&run(&kv, clauses)), expected, "{clauses}");
    }

    // An unsigned field still takes a whole number, and refuses a negative one.
    let many = run(&memory, "WHERE qty > 5 PROJECT id, qty");
    assert_eq!(
        admitted_ids(&many),
        SALES
            .iter()
            .filter(|sale| sale.qty > 5)
            .map(|sale| sale.id.to_owned())
            .collect::<Vec<_>>()
    );
    let text = text("WHERE qty > -1 PROJECT id, qty");
    let refused = bind(
        &parse(&text).unwrap(),
        &Parameters::new(),
        &sale_catalog(&memory),
    )
    .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("does not match accepted types"),
        "{refused}"
    );
}
