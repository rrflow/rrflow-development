use super::*;
use crate::schema::parse_schema;
use crate::syntax::parse_transaction_program;

const CATALOGUE: &str = r#"
TABLE prompt document (title string REQUIRED UNIQUE, score decimal, rank integer, seen unsigned, sum digest, done bool, tags list, meta map, nothing null);
TABLE answer relational (body string) OPEN;
TABLE scratch key_value SCHEMALESS;
TABLE person graph_node (name string);
TABLE caused graph_relation FROM prompt TO prompt|answer (weight decimal) UNIQUE PAIR ON DELETE FROM CASCADE;
TABLE linked graph_relation FROM prompt TO prompt (note string) OPEN;
TABLE embedding vector (model string REQUIRED) OPEN;
TABLE login event (at unsigned REQUIRED);
TABLE reading time_series;
TABLE place geo;
TABLE blob object;
TABLE claim reasoning_claim;
TABLE thought reasoning_record (text string);
TABLE inferred reasoning_event;
TABLE job lifecycle_record (state string);
TABLE moved lifecycle_event;
TABLE rrflow-seat document SCHEMALESS;
TABLE rrflow-link graph_relation FROM prompt TO prompt;
"#;

fn catalogue() -> RuntimeSchemaRegistry {
    parse_schema(CATALOGUE, 1, "write binding catalogue").expect("catalogue parses")
}

fn statements(text: &str) -> Vec<WriteStatement> {
    parse_transaction_program(&format!("BEGIN; {text}; COMMIT;"))
        .unwrap_or_else(|error| panic!("{text}: {error}"))
        .writes()
        .cloned()
        .collect()
}

fn refusal(text: &str, schema: Option<&RuntimeSchemaRegistry>) -> WriteRefusal {
    match bind_writes(&statements(text), schema) {
        Err(refusal) => refusal,
        Ok(bound) => panic!("{text}: expected a write refusal, found {bound:?}"),
    }
}

fn kind(name: &str) -> RuntimeType {
    RuntimeType::new(name).expect("test kind is valid")
}

#[test]
fn values_take_the_declared_field_type() {
    let schema = catalogue();
    let bound = bind_writes(
        &statements(
            r#"PUT record prompt:p1 AT VALID 1100 UNTIL 1900 (title "one", score 1, rank 7, seen 3, sum "ab12", done true, tags (1, "x"), meta MAP ("k" 2), nothing null);
               PUT record prompt:p2 AT VALID 1100 (title "two", score -4, rank -7);
               PUT record prompt:p3 AT VALID 1100 (title "three", score 0.25, seen -0);
               PUT record answer:a1 AT VALID 1100 (body "text", extra 5, gone null);
               PUT record scratch:s1 AT VALID 1100 (anything 1, other null);
               PUT record person:ann AT VALID 1100;
               PUT relation caused:c1 FROM prompt:p1 TO answer:a1 AT VALID 1100 UNTIL 1500 (weight 2);
               PUT relation linked:l1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (note "n", more 0.5);
               RETIRE record person:ann AT VALID 1200;
               RETIRE relation caused:c1 AT VALID 1300"#,
        ),
        Some(&schema),
    )
    .expect("every statement binds");
    assert_eq!(bound.len(), 10);

    let RuntimeMutation::Record { record } = bound[0].mutation() else {
        panic!("expected a record")
    };
    assert_eq!(record.reference, RuntimeRef::new("prompt", "p1").unwrap());
    assert_eq!((record.valid_from, record.valid_to), (1100, Some(1900)));
    assert_eq!(
        record.properties,
        BTreeMap::from([
            ("title".to_owned(), RuntimeValue::String("one".into())),
            ("score".to_owned(), RuntimeValue::Decimal("1".into())),
            ("rank".to_owned(), RuntimeValue::Integer(7)),
            ("seen".to_owned(), RuntimeValue::Unsigned(3)),
            ("sum".to_owned(), RuntimeValue::Digest("ab12".into())),
            ("done".to_owned(), RuntimeValue::Bool(true)),
            (
                "tags".to_owned(),
                RuntimeValue::List(vec![
                    RuntimeValue::Unsigned(1),
                    RuntimeValue::String("x".into())
                ])
            ),
            (
                "meta".to_owned(),
                RuntimeValue::Map(BTreeMap::from([(
                    "k".to_owned(),
                    RuntimeValue::Unsigned(2)
                )]))
            ),
            ("nothing".to_owned(), RuntimeValue::Null),
        ])
    );
    let properties = |index: usize| match bound[index].mutation() {
        RuntimeMutation::Record { record } => record.properties.clone(),
        RuntimeMutation::Relation { relation } => relation.properties.clone(),
        other => panic!("expected a put, found {other:?}"),
    };
    assert_eq!(properties(1)["score"], RuntimeValue::Decimal("-4".into()));
    assert_eq!(properties(1)["rank"], RuntimeValue::Integer(-7));
    assert_eq!(properties(2)["score"], RuntimeValue::Decimal("0.25".into()));
    assert_eq!(properties(2)["seen"], RuntimeValue::Unsigned(0));
    // An undeclared field of an OPEN table, and every field of a SCHEMALESS
    // one, is kept as written.
    assert_eq!(properties(3)["extra"], RuntimeValue::Unsigned(5));
    assert_eq!(properties(3)["gone"], RuntimeValue::Null);
    assert_eq!(properties(4)["anything"], RuntimeValue::Unsigned(1));
    assert_eq!(properties(4)["other"], RuntimeValue::Null);
    assert!(properties(5).is_empty());

    let RuntimeMutation::Relation { relation } = bound[6].mutation() else {
        panic!("expected a relation")
    };
    assert_eq!(relation.from, RuntimeRef::new("prompt", "p1").unwrap());
    assert_eq!(relation.to, RuntimeRef::new("answer", "a1").unwrap());
    assert_eq!((relation.valid_from, relation.valid_to), (1100, Some(1500)));
    assert_eq!(
        relation.properties["weight"],
        RuntimeValue::Decimal("2".into())
    );
    assert_eq!(properties(7)["more"], RuntimeValue::Decimal("0.5".into()));

    // A retirement takes its model from the table, not from the statement.
    for (index, model, id) in [
        (8, RuntimeLogicalModel::GraphNode, "ann"),
        (9, RuntimeLogicalModel::GraphRelation, "c1"),
    ] {
        let RuntimeMutation::Retire { retirement } = bound[index].clone().into_mutation() else {
            panic!("expected a retirement")
        };
        assert_eq!(retirement.model, model);
        assert_eq!(retirement.reference.id.as_str(), id);
    }
    assert_eq!(
        bind_writes(&[], None).expect("nothing binds to nothing"),
        []
    );
}

#[test]
fn binding_refuses_each_mismatch_by_name() {
    let schema = catalogue();
    let table = kind;
    let field = |name: &str| name.to_owned();
    for (text, expected, says) in [
        (
            "PUT record ghost:g1 AT VALID 1100",
            WriteRefusal::UnknownTable {
                table: table("ghost"),
            },
            "table ghost is not defined",
        ),
        (
            "RETIRE relation ghost:g1 AT VALID 1100",
            WriteRefusal::UnknownTable {
                table: table("ghost"),
            },
            "table ghost is not defined",
        ),
        (
            "PUT record caused:c1 AT VALID 1100",
            WriteRefusal::WrongFamily {
                table: table("caused"),
                model: RuntimeLogicalModel::GraphRelation,
                written: WriteFamily::Record,
            },
            "table caused has model graph_relation and is not a record table",
        ),
        (
            "PUT relation prompt:p1 FROM prompt:p1 TO prompt:p2 AT VALID 1100",
            WriteRefusal::WrongFamily {
                table: table("prompt"),
                model: RuntimeLogicalModel::Document,
                written: WriteFamily::Relation,
            },
            "table prompt has model document and is not a relation table",
        ),
        (
            "RETIRE record caused:c1 AT VALID 1100",
            WriteRefusal::WrongFamily {
                table: table("caused"),
                model: RuntimeLogicalModel::GraphRelation,
                written: WriteFamily::Record,
            },
            "is not a record table",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title \"one\", colour \"red\")",
            WriteRefusal::UndeclaredField {
                table: table("prompt"),
                field: field("colour"),
            },
            "table prompt declares no field \"colour\" and is not OPEN",
        ),
        (
            "PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (colour \"red\")",
            WriteRefusal::UndeclaredField {
                table: table("caused"),
                field: field("colour"),
            },
            "table caused declares no field \"colour\"",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title \"one\", score \"high\")",
            WriteRefusal::TypeMismatch {
                table: table("prompt"),
                field: field("score"),
                declared: RuntimeValueType::Decimal,
                found: "string",
            },
            "field \"score\" of table prompt is decimal, not string",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title 7)",
            WriteRefusal::TypeMismatch {
                table: table("prompt"),
                field: field("title"),
                declared: RuntimeValueType::String,
                found: "unsigned",
            },
            "field \"title\" of table prompt is string, not unsigned",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (rank 0.5)",
            WriteRefusal::TypeMismatch {
                table: table("prompt"),
                field: field("rank"),
                declared: RuntimeValueType::Integer,
                found: "decimal",
            },
            "is integer, not decimal",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (nothing 1)",
            WriteRefusal::TypeMismatch {
                table: table("prompt"),
                field: field("nothing"),
                declared: RuntimeValueType::Null,
                found: "unsigned",
            },
            "is null, not unsigned",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (seen -3)",
            WriteRefusal::OutOfRange {
                table: table("prompt"),
                field: field("seen"),
                declared: RuntimeValueType::Unsigned,
                value: "-3".into(),
            },
            "is unsigned, which cannot hold -3",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (rank 18446744073709551615)",
            WriteRefusal::OutOfRange {
                table: table("prompt"),
                field: field("rank"),
                declared: RuntimeValueType::Integer,
                value: "18446744073709551615".into(),
            },
            "is integer, which cannot hold 18446744073709551615",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title null)",
            WriteRefusal::NullValue {
                table: table("prompt"),
                field: field("title"),
                declared: RuntimeValueType::String,
            },
            "field \"title\" of table prompt is string and takes no null",
        ),
        (
            "PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (weight null)",
            WriteRefusal::NullValue {
                table: table("caused"),
                field: field("weight"),
                declared: RuntimeValueType::Decimal,
            },
            "takes no null",
        ),
        (
            "PUT record embedding:e1 AT VALID 1100 (model \"m\")",
            WriteRefusal::UnsupportedModel {
                table: table("embedding"),
                model: RuntimeLogicalModel::Vector,
            },
            "table embedding has model vector; a statement writes record and relation tables only",
        ),
        (
            "RETIRE record login:e1 AT VALID 1100",
            WriteRefusal::UnsupportedModel {
                table: table("login"),
                model: RuntimeLogicalModel::Event,
            },
            "table login has model event",
        ),
    ] {
        let found = refusal(text, Some(&schema));
        assert_eq!(found, expected, "{text}");
        let message = found.to_string();
        assert!(
            message.contains(says),
            "{text}: {message} does not say {says:?}"
        );
    }
    for model in ["reading", "place", "blob"] {
        assert!(matches!(
            refusal(
                &format!("PUT record {model}:x AT VALID 1100"),
                Some(&schema)
            ),
            WriteRefusal::UnsupportedModel { .. }
        ));
    }
    // No schema is its own refusal, apart from an unknown table.
    let none = refusal("PUT record prompt:p1 AT VALID 1100", None);
    assert_eq!(none, WriteRefusal::NoSchema);
    assert!(none.to_string().contains("no schema is committed"));
    // One refused statement binds nothing.
    assert!(bind_writes(
        &statements(
            "PUT record prompt:p1 AT VALID 1100 (title \"one\"); PUT record ghost:g AT VALID 1100"
        ),
        Some(&schema)
    )
    .is_err());
    // A statement built by hand is held to the grammar before the schema.
    let by_hand = WriteStatement::PutRecord(RecordWrite {
        reference: RuntimeRef::new("prompt", "p1").unwrap(),
        valid_from: 1100,
        valid_to: Some(1000),
        fields: BTreeMap::new(),
    });
    assert!(matches!(
        bind_writes(&[by_hand], Some(&schema)),
        Err(WriteRefusal::Statement(reason)) if reason.contains("UNTIL 1000 must be after")
    ));
}

/// S1: a statement reaches the project's own record and relation tables and
/// no table the engine owns, by model or by name, in either verb.
#[test]
fn engine_owned_tables_are_refused_by_model_and_by_name() {
    let schema = catalogue();
    for (name, model) in [
        ("claim", RuntimeLogicalModel::ReasoningClaim),
        ("thought", RuntimeLogicalModel::ReasoningRecord),
        ("inferred", RuntimeLogicalModel::ReasoningEvent),
        ("job", RuntimeLogicalModel::LifecycleRecord),
        ("moved", RuntimeLogicalModel::LifecycleEvent),
    ] {
        for text in [
            format!("PUT record {name}:x AT VALID 1100"),
            format!("RETIRE record {name}:x AT VALID 1100"),
            format!("PUT relation {name}:x FROM prompt:p1 TO prompt:p2 AT VALID 1100"),
            format!("RETIRE relation {name}:x AT VALID 1100"),
        ] {
            let found = refusal(&text, Some(&schema));
            assert_eq!(
                found,
                WriteRefusal::EngineOwnedModel {
                    table: kind(name),
                    model
                },
                "{text}"
            );
            assert!(
                found.to_string().contains("which the engine writes"),
                "{found}"
            );
        }
    }
    for text in [
        "PUT record rrflow-seat:s1 AT VALID 1100 (holder \"ann\")",
        "RETIRE record rrflow-seat:s1 AT VALID 1100",
        "PUT relation rrflow-link:l1 FROM prompt:p1 TO prompt:p2 AT VALID 1100",
        "RETIRE relation rrflow-link:l1 AT VALID 1100",
        // The name is refused before the catalogue is read, so a refusal
        // does not say which engine tables exist.
        "PUT record rrflow-absent:x AT VALID 1100",
    ] {
        let found = refusal(text, Some(&schema));
        assert!(
            matches!(&found, WriteRefusal::EngineOwnedTable { table } if table.as_str().starts_with("rrflow-")),
            "{text}: {found:?}"
        );
        assert!(
            found.to_string().contains("belongs to the engine"),
            "{found}"
        );
    }
}

/// The ends of a relation pass the allow-list the written table passes.
#[test]
fn a_relation_refuses_an_engine_owned_end_by_model_and_by_name() {
    let schema = catalogue();
    for (end, expected) in [
        (
            "rrflow-seat:s1",
            WriteRefusal::EngineOwnedTable {
                table: kind("rrflow-seat"),
            },
        ),
        (
            "rrflow-absent:x",
            WriteRefusal::EngineOwnedTable {
                table: kind("rrflow-absent"),
            },
        ),
        (
            "job:j1",
            WriteRefusal::EngineOwnedModel {
                table: kind("job"),
                model: RuntimeLogicalModel::LifecycleRecord,
            },
        ),
        (
            "thought:t1",
            WriteRefusal::EngineOwnedModel {
                table: kind("thought"),
                model: RuntimeLogicalModel::ReasoningRecord,
            },
        ),
        (
            "ghost:g1",
            WriteRefusal::UnknownTable {
                table: kind("ghost"),
            },
        ),
    ] {
        for text in [
            format!("PUT relation linked:l1 FROM {end} TO prompt:p1 AT VALID 1100"),
            format!("PUT relation linked:l1 FROM prompt:p1 TO {end} AT VALID 1100"),
        ] {
            assert_eq!(refusal(&text, Some(&schema)), expected, "{text}");
        }
    }
    // Which project kinds a relation joins is the commit's rule, not binding's.
    bind_writes(
        &statements("PUT relation linked:l1 FROM answer:a1 TO embedding:e1 AT VALID 1100"),
        Some(&schema),
    )
    .expect("project ends bind");
}
