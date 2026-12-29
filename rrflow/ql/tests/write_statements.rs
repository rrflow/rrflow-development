//! Write statements through the crate's public surface: a program is parsed,
//! its schema statements make one revision, and its writes bind to it.

use rrflow_core::{RuntimeLogicalModel, RuntimeMutation, RuntimeValue};
use rrflow_ql::{
    bind_writes, parse_transaction_program, schema_revision, ProgramMutation, WriteRefusal,
    WriteStatement, MAX_TRANSACTION_STATEMENTS,
};

const DEFINE: &str = "BEGIN; TABLE prompt document (title string REQUIRED UNIQUE, score decimal); \
    TABLE caused graph_relation FROM prompt TO prompt (weight decimal) UNIQUE PAIR ON DELETE FROM CASCADE; COMMIT;";
const WRITE: &str = "BEGIN; PUT record prompt:p1 AT VALID 1100 (score 1, title \"one\"); \
    PUT record prompt:p2 AT VALID 1100 (title \"two\"); \
    PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (weight 0.5); COMMIT;";
const RETIRE: &str = "BEGIN; RETIRE relation caused:c1 AT VALID 1300; COMMIT;";

fn writes(program: &str) -> Vec<WriteStatement> {
    parse_transaction_program(program)
        .unwrap_or_else(|error| panic!("{program}: {error}"))
        .writes()
        .cloned()
        .collect()
}

#[test]
fn a_program_defines_writes_relates_and_retires_in_text() {
    let define = parse_transaction_program(DEFINE).unwrap();
    assert!(define.mutations.is_empty());
    let schema = schema_revision(&define.schema, None).unwrap();

    for text in [WRITE, RETIRE] {
        let program = parse_transaction_program(text).unwrap();
        assert_eq!(program.canonical(), text);
    }
    let bound = bind_writes(&writes(WRITE), Some(&schema)).unwrap();
    assert_eq!(bound.len(), 3);
    let RuntimeMutation::Record { record } = bound[0].mutation() else {
        panic!("expected a record")
    };
    assert_eq!(
        record.properties["score"],
        RuntimeValue::Decimal("1".into())
    );
    let RuntimeMutation::Relation { relation } = bound[2].mutation() else {
        panic!("expected a relation")
    };
    assert_eq!(
        (relation.from.id.as_str(), relation.to.id.as_str()),
        ("p1", "p2")
    );
    let retired = bind_writes(&writes(RETIRE), Some(&schema)).unwrap();
    assert!(matches!(
        retired[0].mutation(),
        RuntimeMutation::Retire { retirement }
            if retirement.model == RuntimeLogicalModel::GraphRelation && retirement.effective_at == 1300
    ));

    // A program that defines a table and writes to it binds against the
    // revision it defines, and against nothing before that revision exists.
    let both = parse_transaction_program(
        "BEGIN; TABLE note document (body string); PUT record note:n1 AT VALID 1100 (body \"b\"); COMMIT;",
    )
    .unwrap();
    let statements = both.writes().cloned().collect::<Vec<_>>();
    assert_eq!(
        bind_writes(&statements, Some(&schema)),
        Err(WriteRefusal::UnknownTable {
            table: rrflow_core::RuntimeType::new("note").unwrap()
        })
    );
    assert_eq!(bind_writes(&statements, None), Err(WriteRefusal::NoSchema));
    let own = schema_revision(&both.schema, Some(&schema)).unwrap();
    assert_eq!(bind_writes(&statements, Some(&own)).unwrap().len(), 1);
}

#[test]
fn a_program_admits_256_statements_of_any_form_and_refuses_one_more() {
    let program = |writes: usize| {
        let mut text = String::from("BEGIN; MUTATE $first; ");
        for index in 0..writes {
            text.push_str(&format!("RETIRE record prompt:p{index} AT VALID 1100; "));
        }
        text.push_str("COMMIT;");
        parse_transaction_program(&text)
    };
    let full = program(MAX_TRANSACTION_STATEMENTS - 1).unwrap();
    assert_eq!(full.mutations.len(), MAX_TRANSACTION_STATEMENTS);
    assert!(matches!(full.mutations[0], ProgramMutation::Binding(_)));
    assert!(program(MAX_TRANSACTION_STATEMENTS).is_err());
}
