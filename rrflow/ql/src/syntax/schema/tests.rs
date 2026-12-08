use super::*;

fn kind(name: &str) -> RuntimeType {
    RuntimeType::new(name).expect("test kind is valid")
}

const CATALOGUE: &str = r#"
DOMAIN billing TITLE "Billing; invoices" DESCRIPTION "Quote \" and slash \\" PARENT default;
CATEGORY stage TITLE "Stage" TARGETS kinds_and_records CARDINALITY single OPEN;
TAG stage draft TITLE "Draft";
TABLE answer document (text string REQUIRED);
TABLE caused graph_relation FROM prompt TO answer|prompt (weight decimal) UNIQUE PAIR MAX OUT 2 MAX IN 3 ON DELETE FROM CASCADE ON DELETE TO REJECT;
TABLE claim reasoning_claim;
TABLE embedding vector (model string REQUIRED) OPEN;
TABLE login event SUBJECT REQUIRED OF prompt (at unsigned REQUIRED);
TABLE prompt document ("odd name" string, title string REQUIRED UNIQUE);
TABLE scratch document SCHEMALESS;
KIND prompt IN DOMAIN billing;
COLLECTION prompt-text IN DOMAIN billing;
KIND prompt TAG stage draft;
"#;

#[test]
fn a_catalogue_reads_and_prints_as_the_same_catalogue() {
    let registry = parse_schema(CATALOGUE, 4, "test catalogue").expect("catalogue parses");
    assert_eq!(registry.revision, 4);
    assert_eq!(registry.tables.len(), 7);
    let relation = &registry.relations[&kind("caused")];
    assert_eq!(relation.max_outgoing, Some(2));
    assert_eq!(
        relation.on_delete_from,
        Some(RuntimeReferentialAction::Cascade)
    );
    assert!(registry.events[&kind("login")].subject_required);
    assert_eq!(
        registry.organisation.domains[&kind("billing")].title,
        "Billing; invoices"
    );
    assert_eq!(
        registry.organisation.domains[&kind("billing")].description,
        "Quote \" and slash \\"
    );
    assert!(registry.records[&kind("prompt")]
        .properties
        .contains_key("odd name"));

    let text = schema_text(&registry);
    let again = parse_schema(&text, 4, "test catalogue").expect("printed catalogue parses");
    assert_eq!(again, registry);
    assert_eq!(schema_text(&again), text);
}

#[test]
fn a_program_carries_organisation_and_quoted_semicolons() {
    let program = parse_transaction_program(
        r#"BEGIN; DOMAIN ops TITLE "Ops; on call"; TABLE page document (who string); KIND page IN DOMAIN ops; COMMIT;"#,
    )
    .expect("program parses");
    assert_eq!(program.schema.len(), 3);
    let registry = schema_revision(&program.schema, None).expect("revision applies");
    assert_eq!(registry.revision, 1);
    assert_eq!(
        registry.organisation.kind_domains[&kind("page")],
        kind("ops")
    );
}

#[test]
fn drop_removes_a_table_and_its_memberships() {
    let current = parse_schema(
        "TABLE page document; TABLE note document; DOMAIN ops TITLE \"Ops\"; \
         CATEGORY stage TITLE \"Stage\" TARGETS kinds CARDINALITY single; \
         TAG stage draft TITLE \"Draft\"; KIND page IN DOMAIN ops; KIND page TAG stage draft",
        1,
        "base",
    )
    .expect("catalogue parses");
    let next = schema_revision(
        &[SchemaStatement::Drop { kind: kind("page") }],
        Some(&current),
    )
    .expect("drop applies");
    assert_eq!(next.revision, 2);
    assert!(!next.tables.contains_key(&kind("page")));
    assert!(!next.organisation.kind_domains.contains_key(&kind("page")));
    assert!(!next.organisation.kind_tags.contains_key(&kind("page")));
}

#[test]
fn refusals_name_what_is_wrong() {
    for (text, expected) in [
        (
            "TABLE x vector (a string UNIQUE)",
            "only a record table's field can be UNIQUE",
        ),
        (
            "TABLE x graph_relation FROM a TO b (w decimal UNIQUE)",
            "use UNIQUE PAIR",
        ),
        ("TABLE x document (a text)", "unknown field type"),
        ("TABLE x spreadsheet", "unknown table model"),
        ("TAG nope draft TITLE \"Draft\"", "no such category"),
        ("DOMAIN d TITLE \"open", "unterminated string"),
        ("TABLE x document SCHEMALESS (a string)", "unexpected text"),
        ("MUTATE $a", "expected a schema statement"),
    ] {
        let error = parse_schema(text, 1, "refusal").expect_err(text);
        assert!(
            error.to_string().contains(expected),
            "{text}: {error} does not say {expected:?}"
        );
    }
}
