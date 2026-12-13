use super::*;
use crate::schema::{parse_schema, schema_revision, schema_text};
use rrflow_core::{RuntimeValue, RuntimeValueCheck};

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
TABLE item document (price decimal ASSERT price >= 0.5 AND price < 100, size string REQUIRED ASSERT size IN ("s", "m") AND size LENGTH <= 2, qty integer ASSERT qty > -1, sku string ASSERT sku MATCHES "^[A-Z]{3}-\\d+$", tags list ASSERT tags LENGTH >= 1);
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
    assert_eq!(registry.tables.len(), 8);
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

    let item = &registry.records[&kind("item")].properties;
    assert_eq!(
        item["price"].checks,
        [
            RuntimeValueCheck::AtLeast(RuntimeValue::Decimal("0.5".into())),
            RuntimeValueCheck::Below(RuntimeValue::Decimal("100".into())),
        ]
    );
    assert_eq!(
        item["size"].checks[0],
        RuntimeValueCheck::OneOf(vec![
            RuntimeValue::String("s".into()),
            RuntimeValue::String("m".into())
        ])
    );
    assert_eq!(
        item["qty"].checks,
        [RuntimeValueCheck::Above(RuntimeValue::Integer(-1))]
    );
    assert_eq!(item["tags"].checks, [RuntimeValueCheck::LengthAtLeast(1)]);
    assert_eq!(
        item["sku"].checks,
        [RuntimeValueCheck::Matches(r"^[A-Z]{3}-\d+$".into())]
    );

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
        (
            "TABLE x document (a integer ASSERT b >= 0)",
            "an ASSERT on field \"a\" must name it",
        ),
        (
            "TABLE x document (a bool ASSERT a >= true)",
            ">= does not apply to bool fields",
        ),
        (
            "TABLE x document (a integer ASSERT a LENGTH <= 2)",
            "LENGTH does not apply to integer fields",
        ),
        (
            "TABLE x document (a list ASSERT a IN (1))",
            "IN does not apply to list fields",
        ),
        (
            "TABLE x document (a integer ASSERT a >= 1.5)",
            "expected a value of type integer",
        ),
        (
            "TABLE x document (a string ASSERT a == \"b\")",
            "unknown comparison",
        ),
        (
            "TABLE x document (a integer ASSERT a MATCHES \"1\")",
            "MATCHES does not apply to integer fields",
        ),
        (
            "TABLE x document (a string ASSERT a MATCHES \"(\")",
            "is not a valid pattern",
        ),
        (
            "TABLE x document (a string ASSERT a MATCHES abc)",
            "expected a pattern in double quotes",
        ),
        (
            "TABLE p document SCHEMALESS; TABLE e graph_relation FROM p TO nowhere",
            "table e names nowhere, which is not a table",
        ),
        (
            "TABLE p document SCHEMALESS; TABLE seen event SUBJECT REQUIRED OF ghost",
            "table seen names ghost, which is not a table",
        ),
    ] {
        let error = parse_schema(text, 1, "refusal").expect_err(text);
        assert!(
            error.to_string().contains(expected),
            "{text}: {error} does not say {expected:?}"
        );
    }
}

/// The engram organisation rules, checked where the catalogue is read: in
/// rrflowQL text, validated by the schema authority.
#[test]
fn organisation_refusals_name_the_rule() {
    let tables = "TABLE invoice document SCHEMALESS; TABLE rrflow-seat document SCHEMALESS;";
    let billing = "DOMAIN billing TITLE \"Billing\";";
    let lifecycle = |targets: &str| {
        format!(
            "CATEGORY lifecycle TITLE \"Lifecycle\" TARGETS {targets} CARDINALITY single; \
             TAG lifecycle active TITLE \"Active\"; TAG lifecycle retired TITLE \"Retired\";"
        )
    };
    for (statements, expected) in [
        (
            "DOMAIN default TITLE \"Default\"".to_owned(),
            "built in or reserved",
        ),
        (
            "DOMAIN rrflow-private TITLE \"Private\"".to_owned(),
            "built in or reserved",
        ),
        (
            "DOMAIN billing TITLE \"Billing\" PARENT rrflow".to_owned(),
            "inside rrflow",
        ),
        (
            "DOMAIN billing TITLE \"Billing\" PARENT missing".to_owned(),
            "unknown parent",
        ),
        (
            "DOMAIN a TITLE \"A\" PARENT b; DOMAIN b TITLE \"B\" PARENT a".to_owned(),
            "its own ancestor",
        ),
        ("DOMAIN billing TITLE \" \"".to_owned(), "needs a title"),
        (
            format!("{billing} KIND invoice IN DOMAIN shipping"),
            "unknown domain",
        ),
        (
            format!("{billing} KIND invoice IN DOMAIN default"),
            "omit the entry",
        ),
        (
            format!("{billing} KIND customer IN DOMAIN billing"),
            "unregistered table type",
        ),
        (
            format!("{billing} KIND rrflow-seat IN DOMAIN billing"),
            "always belongs to rrflow",
        ),
        (
            "KIND invoice IN DOMAIN rrflow".to_owned(),
            "cannot be placed in rrflow",
        ),
        (
            "KIND invoice TAG lifecycle active".to_owned(),
            "unknown category",
        ),
        (
            format!("{} KIND invoice TAG lifecycle active", lifecycle("records")),
            "does not tag table types",
        ),
        (
            format!(
                "{} KIND invoice TAG lifecycle active; KIND invoice TAG lifecycle retired",
                lifecycle("kinds")
            ),
            "single-tag category",
        ),
        ("DOMAIN billing TITLE \"Billing\"".to_owned(), "table"),
    ] {
        let text = if expected == "table" {
            statements.clone()
        } else {
            format!("{tables} {statements}")
        };
        let error = parse_schema(&text, 1, "refusal").expect_err(&text);
        assert!(
            error.to_string().contains(expected),
            "{text}: {error} does not say {expected:?}"
        );
    }
    let accepted = format!(
        "{tables} DOMAIN billing TITLE \"Billing\" DESCRIPTION \"Invoices and payments\"; \
         DOMAIN invoices TITLE \"Invoices\" PARENT billing; {} \
         KIND invoice IN DOMAIN invoices; COLLECTION invoice-text IN DOMAIN invoices; \
         KIND invoice TAG lifecycle active",
        lifecycle("kinds_and_records")
    );
    let registry = parse_schema(&accepted, 1, "organise the engram").unwrap();
    assert_eq!(
        registry.organisation.kind_domains[&kind("invoice")],
        kind("invoices")
    );
    assert!(!registry
        .organisation
        .kind_domains
        .contains_key(&kind("rrflow-seat")));
}
