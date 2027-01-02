//! Stored parameters: defined by a schema statement, listed by
//! `FROM schema:parameter`, and read by any query as `$name`.

use super::*;

const SCHEMA: &str =
    "TABLE item document (region string, qty unsigned REQUIRED, price integer REQUIRED);\n\
     PARAM as_of VALUE 100;\n\
     PARAM factor VALUE -2 DESCRIPTION \"Refunds count double; \\\"quoted\\\"\";\n\
     PARAM floor VALUE 1.5;\n\
     PARAM limits VALUE MAP (\"high\" 10, \"low\" 1);\n\
     PARAM regions VALUE (\"north\", \"south\", null);\n\
     PARAM shown VALUE true;\n";

/// (id, region, qty, price)
const ITEMS: &[(&str, Option<&str>, u64, i64)] = &[
    ("i1", Some("north"), 2, 10),
    ("i2", Some("east"), 1, 25),
    ("i3", Some("south"), 5, -4),
    ("i4", None, 3, 7),
];

fn scope() -> ScopeId {
    ScopeId::new("instance:test").unwrap()
}

/// Commits a whole schema text as the next revision, with any records.
fn commit<E: StorageEngine>(engine: &E, schema: &str, revision: u64, items: bool) -> u64 {
    let head = engine.runtime().read_stamp(&scope()).unwrap().commit_cursor;
    let mut mutations = vec![RuntimeMutation::Schema {
        registry: rrflow_ql::parse_schema(schema, revision, "parameters").unwrap(),
    }];
    for (id, region, qty, price) in ITEMS.iter().filter(|_| items) {
        let mut properties = RuntimeProperties::from([
            ("qty".into(), RuntimeValue::Unsigned(*qty)),
            ("price".into(), RuntimeValue::Integer(*price)),
        ]);
        if let Some(region) = region {
            properties.insert("region".into(), value(region));
        }
        mutations.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new("item", *id).unwrap(),
                valid_from: 10,
                valid_to: None,
                properties,
            },
        });
    }
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at: 100,
            actor: "agent:parameters".into(),
            expected_cursor: head,
            mutations,
        })
        .unwrap()
        .last_cursor
}

fn run<E: StorageEngine>(
    engine: &E,
    text: &str,
    given: &[(&str, RuntimeValue)],
) -> Result<Vec<rrflow_ql::QueryRow>, Error> {
    let parameters = given
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect::<Parameters>();
    let snapshot = SnapshotStore::capture(engine).unwrap();
    StampedQueryPipeline::new(&snapshot, &scope(), 100)
        .unwrap()
        .run(
            &parse(text).unwrap(),
            &parameters,
            &ExecutionBudget::default(),
        )
        .map(|run| flattened_rows(&run.execution))
}

fn ids(rows: &[rrflow_ql::QueryRow]) -> Vec<RuntimeValue> {
    rows.iter().map(|row| row.values["id"].clone()).collect()
}

fn both(
    test: impl Fn(&dyn Fn(&str, &[(&str, RuntimeValue)]) -> Result<Vec<rrflow_ql::QueryRow>, Error>),
) {
    let memory = RrflowMxStore::new();
    commit(&memory, SCHEMA, 1, true);
    test(&|text, given| run(&memory, text, given));
    let root = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(root.path()).unwrap();
    commit(&kv, SCHEMA, 1, true);
    test(&|text, given| run(&kv, text, given));
}

#[test]
fn the_schema_lists_its_parameters_with_their_values_as_written() {
    both(|run| {
        let rows = run(
            "FROM schema:parameter AT VALID 1 KNOWN HEAD PROJECT parameter, value, value_type, value_text, description, statement ORDER BY parameter",
            &[],
        )
        .unwrap();
        let column = |name: &str| {
            rows.iter()
                .map(|row| row.values[name].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            column("parameter"),
            ["as_of", "factor", "floor", "limits", "regions", "shown"].map(value)
        );
        assert_eq!(
            column("value_type"),
            ["unsigned", "integer", "decimal", "map", "list", "bool"].map(value)
        );
        assert_eq!(
            column("value_text"),
            [
                "100",
                "-2",
                "1.5",
                "MAP (\"high\" 10, \"low\" 1)",
                "(\"north\", \"south\", null)",
                "true"
            ]
            .map(value)
        );
        assert_eq!(rows[0].values["value"], RuntimeValue::Unsigned(100));
        assert_eq!(rows[1].values["value"], RuntimeValue::Integer(-2));
        assert_eq!(rows[2].values["value"], RuntimeValue::Decimal("1.5".into()));
        assert_eq!(
            rows[4].values["value"],
            RuntimeValue::List(vec![value("north"), value("south"), RuntimeValue::Null])
        );
        assert_eq!(
            rows[1].values["description"],
            value("Refunds count double; \"quoted\"")
        );
        assert_eq!(rows[0].values["description"], RuntimeValue::Null);
        assert_eq!(
            rows[1].values["statement"],
            value("PARAM factor VALUE -2 DESCRIPTION \"Refunds count double; \\\"quoted\\\"\";\n")
        );
        assert_eq!(rows[0].identity, "schema:parameter:as_of");
    });
}

#[test]
fn a_query_reads_a_stored_parameter_and_the_callers_value_wins() {
    both(|run| {
        // The valid time, a list after IN (with its null), a number in arithmetic
        // and a decimal in a comparison all come from the schema.
        // qty * factor: -4, -2, -10, -6. regions: north, south, null.
        let text = "FROM record:item AT VALID $as_of KNOWN HEAD WHERE region IN ($regions) AND qty * $factor < 0 - 5 PROJECT id ORDER BY id";
        assert_eq!(ids(&run(text, &[]).unwrap()), [value("i3"), value("i4")]);
        // 1.5 < qty: 2, 5, 3.
        assert_eq!(
            ids(&run(
                "FROM record:item AT VALID $as_of KNOWN HEAD WHERE $floor < qty AND $shown = true PROJECT id ORDER BY id",
                &[]
            )
            .unwrap()),
            [value("i1"), value("i3"), value("i4")]
        );
        // A map is a value too: its entries are counted.
        let counted = run(
            "FROM record:item AT VALID $as_of KNOWN HEAD WHERE id = \"i1\" PROJECT id, length($limits) + qty AS more",
            &[],
        )
        .unwrap();
        assert_eq!(counted[0].values["more"], RuntimeValue::Unsigned(4));
        // A value the caller sends replaces the stored one for that query.
        assert_eq!(
            ids(&run(text, &[("factor", RuntimeValue::Integer(-3))]).unwrap()),
            [value("i1"), value("i3"), value("i4")]
        );
        assert_eq!(
            ids(&run(
                text,
                &[("regions", RuntimeValue::List(vec![value("east")]))]
            )
            .unwrap()),
            Vec::<RuntimeValue>::new()
        );
        // A name neither stored nor sent is still missing.
        assert!(run(
            "FROM record:item AT VALID $as_of KNOWN HEAD WHERE qty > $nobody PROJECT id",
            &[]
        )
        .unwrap_err()
        .to_string()
        .contains("missing query parameter $nobody"));
        // A stored value is checked against the field like a sent one.
        assert!(run(
            "FROM record:item AT VALID $as_of KNOWN HEAD WHERE qty = $shown PROJECT id",
            &[]
        )
        .unwrap_err()
        .to_string()
        .contains("does not match accepted types"));
    });
}

#[test]
fn a_parameter_is_replaced_dropped_and_read_as_the_known_cursor_saw_it() {
    let memory = RrflowMxStore::new();
    let first = commit(&memory, SCHEMA, 1, true);
    // The whole schema again, with one value changed and one parameter gone.
    let changed = SCHEMA
        .replace("PARAM factor VALUE -2", "PARAM factor VALUE 7")
        .replace("PARAM shown VALUE true;\n", "");
    commit(&memory, &changed, 2, false);
    let text = |known: &str| {
        format!("FROM record:item AT VALID 100 KNOWN {known} WHERE id = \"i1\" PROJECT id, qty * $factor AS scaled")
    };
    assert_eq!(
        run(&memory, &text("HEAD"), &[]).unwrap()[0].values["scaled"],
        // Both sides are unsigned now, so the product is.
        RuntimeValue::Unsigned(14)
    );
    // A query at the earlier cursor reads the earlier value.
    assert_eq!(
        run(&memory, &text(&first.to_string()), &[]).unwrap()[0].values["scaled"],
        RuntimeValue::Integer(-4)
    );
    assert!(run(
        &memory,
        "FROM record:item AT VALID 100 KNOWN HEAD WHERE $shown = true PROJECT id",
        &[]
    )
    .unwrap_err()
    .to_string()
    .contains("missing query parameter $shown"));
    let listed = run(
        &memory,
        "FROM schema:parameter AT VALID 1 KNOWN HEAD PROJECT COUNT(*)",
        &[],
    )
    .unwrap();
    assert_eq!(listed[0].values["count"], RuntimeValue::Unsigned(5));
}

#[test]
fn parameter_statements_read_back_and_refuse_what_they_cannot_hold() {
    use rrflow_ql::{parse_transaction_program, schema_text};
    let registry = rrflow_ql::parse_schema(SCHEMA, 1, "parameters").unwrap();
    // The catalogue prints as text that reads back as the same catalogue.
    let printed = schema_text(&registry);
    assert!(
        printed.contains("PARAM limits VALUE MAP (\"high\" 10, \"low\" 1);\n"),
        "{printed}"
    );
    assert_eq!(
        rrflow_ql::parse_schema(&printed, 1, "parameters").unwrap(),
        registry
    );
    // A catalogue with no parameter keeps the digest it had before parameters existed.
    let plain = rrflow_ql::parse_schema("TABLE item document (qty unsigned);", 1, "plain").unwrap();
    assert!(!serde_json::to_string(&plain)
        .unwrap()
        .contains("parameters"));
    // A transaction program carries the statements, and DROP PARAM.
    let program = parse_transaction_program(
        "BEGIN; PARAM greeting VALUE \"hi; there\"; DROP PARAM floor; COMMIT;",
    )
    .unwrap();
    assert_eq!(
        program.canonical(),
        "BEGIN; PARAM greeting VALUE \"hi; there\"; DROP PARAM floor; COMMIT;"
    );
    let next = rrflow_ql::schema_revision(&program.schema, Some(&registry)).unwrap();
    assert_eq!(next.parameters["greeting"].value, value("hi; there"));
    assert!(!next.parameters.contains_key("floor"));
    let refused = |statement: &str| {
        let program = format!("BEGIN; {statement}; COMMIT;");
        match parse_transaction_program(&program) {
            Err(error) => error.to_string(),
            Ok(program) => rrflow_ql::schema_revision(&program.schema, Some(&registry))
                .expect_err(statement)
                .to_string(),
        }
    };
    assert!(refused("PARAM bad-name VALUE 1").contains("invalid parameter name"));
    assert!(refused("PARAM x VALUE").contains("expected a value"));
    assert!(refused("PARAM x VALUE north").contains("expected a value, found \"north\""));
    assert!(refused("PARAM x VALUE (1, 2").contains("expected , or ) in a list"));
    assert!(refused("PARAM x VALUE MAP (\"a\" 1, \"a\" 2)").contains("names \"a\" twice"));
    assert!(refused("PARAM x VALUE 99999999999999999999").contains("outside the unsigned range"));
    assert!(refused("PARAM x VALUE ((((((((1))))))))").contains("nests at most 8 deep"));
    assert!(refused("PARAM x VALUE 1 extra").contains("unexpected text"));
    assert!(refused("DROP PARAM nobody").contains("no such parameter"));
}
