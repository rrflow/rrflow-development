use super::*;

fn reference(kind: &str, id: &str) -> RuntimeRef {
    RuntimeRef::new(kind, id).expect("test reference is valid")
}

#[test]
fn write_statements_parse_and_print_as_the_same_program() {
    let program = parse_transaction_program(
        r#"begin; TABLE prompt document (title string REQUIRED, score decimal);
           put record prompt:p1 at valid 1100 ( title "one; \"quoted\"" , score 1 );
           PUT record prompt:p2 AT VALID 1100 UNTIL 1900 ("odd name" (1, -2, "x"), meta MAP ("k" true));
           PUT record prompt:p3 AT VALID 1100 (zero -0, zeros (-0, MAP ("z" -0)));
           MUTATE $extra;
           PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (weight 0.5);
           retire relation caused:c1 at valid 1300; RETIRE record prompt:p3 AT VALID 1400; commit;"#,
    )
    .expect("program parses");
    assert_eq!(program.schema.len(), 1);
    assert_eq!(program.bindings().collect::<Vec<_>>(), ["extra"]);
    assert_eq!(program.writes().count(), 6);
    assert_eq!(
        program.mutations[0],
        ProgramMutation::Write(WriteStatement::PutRecord(RecordWrite {
            reference: reference("prompt", "p1"),
            valid_from: 1100,
            valid_to: None,
            fields: BTreeMap::from([
                ("score".to_owned(), RuntimeValue::Unsigned(1)),
                (
                    "title".to_owned(),
                    RuntimeValue::String("one; \"quoted\"".into())
                ),
            ]),
        }))
    );
    assert_eq!(
        program.mutations[4],
        ProgramMutation::Write(WriteStatement::PutRelation(RelationWrite {
            reference: reference("caused", "c1"),
            from: reference("prompt", "p1"),
            to: reference("prompt", "p2"),
            valid_from: 1100,
            valid_to: None,
            fields: BTreeMap::from([("weight".to_owned(), RuntimeValue::Decimal("0.5".into()))]),
        }))
    );
    assert_eq!(
        program.mutations[5],
        ProgramMutation::Write(WriteStatement::Retire(Retirement {
            family: WriteFamily::Relation,
            reference: reference("caused", "c1"),
            effective_at: 1300,
        }))
    );
    let text = program.canonical();
    assert_eq!(
        text,
        "BEGIN; TABLE prompt document (title string REQUIRED, score decimal); \
         PUT record prompt:p1 AT VALID 1100 (score 1, title \"one; \\\"quoted\\\"\"); \
         PUT record prompt:p2 AT VALID 1100 UNTIL 1900 (meta MAP (\"k\" true), \"odd name\" (1, -2, \"x\")); \
         PUT record prompt:p3 AT VALID 1100 (zero 0, zeros (0, MAP (\"z\" 0))); MUTATE $extra; \
         PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (weight 0.5); \
         RETIRE relation caused:c1 AT VALID 1300; RETIRE record prompt:p3 AT VALID 1400; COMMIT;"
    );
    let again = parse_transaction_program(&text).expect("printed program parses");
    assert_eq!(again, program);
    assert_eq!(again.canonical(), text);
    let json = serde_json::to_string(&program).expect("program serializes");
    assert_eq!(
        serde_json::from_str::<TransactionProgram>(&json).expect("program deserializes"),
        program
    );
}

/// `MUTATE $x` is unchanged, so a program of bindings keeps its text and the
/// digest the engine takes of it.
#[test]
fn a_program_of_bindings_prints_as_it_did_before_write_statements() {
    let program = parse_transaction_program("BEGIN; MUTATE $schema; MUTATE $first; COMMIT;")
        .expect("program parses");
    assert_eq!(
        program.canonical(),
        "BEGIN; MUTATE $schema; MUTATE $first; COMMIT;"
    );
    assert_eq!(program.writes().count(), 0);
}

#[test]
fn refusals_name_what_is_wrong() {
    for (statement, expected) in [
        (
            "PUT record prompt:p1 (title \"one\")",
            "PUT needs AT VALID <time>",
        ),
        ("PUT record prompt:p1 AT 1100", "PUT needs AT VALID <time>"),
        ("RETIRE record prompt:p1", "RETIRE needs AT VALID <time>"),
        (
            "PUT record prompt:p1 AT VALID 1100 (title \"one\", title \"two\")",
            "field \"title\" is written twice",
        ),
        (
            "PUT record prompt AT VALID 1100",
            "expected a reference written kind:id, found \"prompt\"",
        ),
        (
            "PUT record prompt: AT VALID 1100",
            "names no id after the colon",
        ),
        ("PUT record Prompt:p1 AT VALID 1100", "canonical id"),
        ("PUT record prompt:cursor:7 AT VALID 1100", "canonical id"),
        (
            "PUT relation caused:c1 AT VALID 1100",
            "PUT relation names both ends before AT VALID",
        ),
        (
            "PUT relation caused:c1 FROM prompt:p1 AT VALID 1100",
            "PUT relation names both ends before AT VALID",
        ),
        (
            "PUT record prompt:p1 FROM prompt:p2 AT VALID 1100",
            "PUT record takes no FROM or TO",
        ),
        ("PUT prompt:p1 AT VALID 1100", "expected record or relation"),
        (
            "RETIRE event login:e1 AT VALID 1100",
            "expected record or relation",
        ),
        (
            "PUT record prompt:p1 AT VALID 0",
            "a whole number above zero",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 UNTIL 1100",
            "UNTIL 1100 must be after AT VALID 1100",
        ),
        (
            "RETIRE record prompt:p1 AT VALID 1100 UNTIL 1200",
            "RETIRE takes one time",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 ()",
            "expected a field name",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title one)",
            "expected a value, found \"one\"",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title \"one\"",
            "expected , or ) after a field's value",
        ),
        (
            "PUT record prompt:p1 AT VALID 1100 (title \"one\") extra",
            "unexpected text after the statement",
        ),
    ] {
        let error = parse_write_statement(statement, 0).expect_err(statement);
        assert!(
            error.message.contains(expected),
            "{statement}: {error} does not say {expected:?}"
        );
        let program = format!("BEGIN; {statement}; COMMIT;");
        let error = parse_transaction_program(&program).expect_err(&program);
        assert!(
            error.message.contains(expected),
            "{program}: {error} does not say {expected:?}"
        );
        assert!(error.offset >= "BEGIN; ".len() && error.offset <= program.len());
    }
    for (program, expected) in [
        (
            "BEGIN; PUT record prompt:p1 AT VALID 1100; TABLE prompt document; COMMIT;",
            "schema statements come before PUT, RETIRE and MUTATE statements",
        ),
        (
            "BEGIN; RETIRE record prompt:p1 AT VALID 1100; DROP TABLE prompt; COMMIT;",
            "schema statements come before PUT, RETIRE and MUTATE statements",
        ),
        (
            "BEGIN; INSERT record prompt:p1 AT VALID 1100; COMMIT;",
            "transaction statements must be schema statements, PUT, RETIRE or MUTATE $binding",
        ),
    ] {
        let error = parse_transaction_program(program).expect_err(program);
        assert!(
            error.message.contains(expected),
            "{program}: {error} does not say {expected:?}"
        );
    }
}

/// A tree built without the parser is held to the parser's rules.
#[test]
fn a_statement_built_by_hand_is_valid_only_if_it_reads_back() {
    let record = |valid_to, fields| {
        WriteStatement::PutRecord(RecordWrite {
            reference: reference("prompt", "p1"),
            valid_from: 1100,
            valid_to,
            fields,
        })
    };
    record(Some(1200), BTreeMap::new())
        .validate()
        .expect("a later end is valid");
    for invalid in [
        record(Some(1100), BTreeMap::new()),
        record(
            None,
            BTreeMap::from([("sum".to_owned(), RuntimeValue::Digest("ab".into()))]),
        ),
        record(
            None,
            BTreeMap::from([("n".to_owned(), RuntimeValue::Decimal("one".into()))]),
        ),
        record(None, BTreeMap::from([(String::new(), RuntimeValue::Null)])),
        WriteStatement::Retire(Retirement {
            family: WriteFamily::Record,
            reference: RuntimeRef::event(RuntimeType::new("login").unwrap(), 7),
            effective_at: 1100,
        }),
        WriteStatement::Retire(Retirement {
            family: WriteFamily::Record,
            reference: reference("prompt", "p1"),
            effective_at: 0,
        }),
    ] {
        assert!(invalid.validate().is_err(), "{invalid:?}");
        let program = TransactionProgram {
            contract_version: QUERY_CONTRACT_VERSION,
            schema: Vec::new(),
            mutations: vec![ProgramMutation::Write(invalid)],
            disposition: TransactionDisposition::Commit,
        };
        assert!(program.validate().is_err());
    }
}

/// Every statement counts toward the program's limit, whichever form it has.
#[test]
fn write_statements_count_toward_the_statement_limit() {
    let program = |writes: usize, bindings: usize| {
        let mut text = String::from("BEGIN; TABLE prompt document SCHEMALESS; ");
        for index in 0..writes {
            text.push_str(&format!("PUT record prompt:p{index} AT VALID 1100; "));
        }
        for index in 0..bindings {
            text.push_str(&format!("MUTATE $b{index}; "));
        }
        text.push_str("COMMIT;");
        parse_transaction_program(&text)
    };
    let at_limit = program(MAX_TRANSACTION_STATEMENTS - 1, 0).expect("the limit is admitted");
    assert_eq!(at_limit.writes().count(), MAX_TRANSACTION_STATEMENTS - 1);
    program(MAX_TRANSACTION_STATEMENTS - 3, 2).expect("the limit is admitted in both forms");
    for (writes, bindings) in [
        (MAX_TRANSACTION_STATEMENTS, 0),
        (MAX_TRANSACTION_STATEMENTS - 3, 3),
    ] {
        let error = program(writes, bindings).expect_err("one over the limit is refused");
        assert!(
            error.message.contains("requires 1..=256 statements"),
            "{error}"
        );
    }
}
