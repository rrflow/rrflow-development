//! `FROM schema:table`, `schema:domain` and `schema:category` describe the
//! schema in force from inside rrflowQL, through the same stamped pipeline as
//! every other read.

use super::*;

const SCHEMA: &str = "DOMAIN ops TITLE \"Ops\" DESCRIPTION \"On call\";\n\
     CATEGORY stage TITLE \"Stage\" TARGETS kinds CARDINALITY single OPEN;\n\
     TAG stage draft TITLE \"Draft\";\n\
     TABLE page document (who string REQUIRED, rank integer ASSERT rank >= 0);\n\
     TABLE note document SCHEMALESS;\n\
     TABLE cites graph_relation FROM page TO note;\n\
     KIND page IN DOMAIN ops;\n\
     KIND page TAG stage draft;\n";

fn commit_schema<E: StorageEngine>(engine: &E, text: &str, revision: u64) -> u64 {
    let scope = ScopeId::new("instance:test").unwrap();
    let head = engine.runtime().read_stamp(&scope).unwrap().commit_cursor;
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope,
            at: 100,
            actor: "agent:schema-description".into(),
            expected_cursor: head,
            mutations: vec![RuntimeMutation::Schema {
                registry: rrflow_ql::parse_schema(text, revision, "describe").unwrap(),
            }],
        })
        .unwrap()
        .last_cursor
}

fn rows<E: StorageEngine>(engine: &E, text: &str) -> Vec<rrflow_ql::QueryRow> {
    let read = engine
        .runtime()
        .read_stamp(&ScopeId::new("instance:test").unwrap())
        .unwrap();
    let run = StampedQueryPipeline::new(engine, read)
        .unwrap()
        .run(
            &parse(text).unwrap(),
            &Parameters::new(),
            &ExecutionBudget::default(),
        )
        .unwrap();
    flattened_rows(&run.execution)
}

fn text(row: &rrflow_ql::QueryRow, field: &str) -> String {
    match &row.values[field] {
        RuntimeValue::String(value) => value.clone(),
        other => panic!("{field} is {other:?}"),
    }
}

#[test]
fn the_schema_describes_its_tables_domains_and_categories() {
    let engine = RrflowMxStore::new();
    commit_schema(&engine, SCHEMA, 1);

    let tables = rows(&engine, "FROM schema:table AT VALID 0 KNOWN HEAD PROJECT *");
    assert_eq!(
        tables
            .iter()
            .map(|row| text(row, "table"))
            .collect::<Vec<_>>(),
        ["cites", "note", "page"]
    );
    let page = &tables[2];
    assert_eq!(page.identity, "schema:table:page");
    assert_eq!(text(page, "model"), "document");
    assert_eq!(text(page, "mode"), "strict");
    assert_eq!(text(page, "domain"), "ops");
    assert_eq!(page.values["open"], RuntimeValue::Bool(false));
    assert_eq!(page.values["schema_revision"], RuntimeValue::Unsigned(1));
    assert_eq!(
        page.values["tags"],
        RuntimeValue::List(vec![RuntimeValue::Map(BTreeMap::from([
            ("category".into(), RuntimeValue::String("stage".into())),
            ("tag".into(), RuntimeValue::String("draft".into())),
        ]))])
    );
    let RuntimeValue::Map(properties) = &page.values["properties"] else {
        panic!("properties is a map");
    };
    assert_eq!(
        properties.keys().collect::<Vec<_>>(),
        ["rank", "who"],
        "every declared field is described"
    );
    assert_eq!(
        text(page, "statement"),
        "TABLE page document (rank integer ASSERT rank >= 0, who string REQUIRED);\n"
    );
    // The statement is the engine's own text: parsing it alone gives the table back.
    assert!(
        rrflow_ql::parse_schema(&text(page, "statement"), 1, "round trip")
            .unwrap()
            .tables
            .contains_key(&RuntimeType::new("page").unwrap())
    );
    assert_eq!(
        tables[1].values["mode"],
        RuntimeValue::String("schemaless".into())
    );
    assert_eq!(
        tables[1].values["domain"],
        RuntimeValue::String("default".into())
    );
    assert!(matches!(tables[0].values["relation"], RuntimeValue::Map(_)));
    assert_eq!(tables[0].values["record"], RuntimeValue::Null);

    let domains = rows(
        &engine,
        "FROM schema:domain AT VALID 0 KNOWN HEAD PROJECT *",
    );
    assert_eq!(domains.len(), 1);
    assert_eq!(text(&domains[0], "domain"), "ops");
    assert_eq!(text(&domains[0], "description"), "On call");
    assert_eq!(domains[0].values["parent"], RuntimeValue::Null);

    let categories = rows(
        &engine,
        "FROM schema:category AT VALID 0 KNOWN HEAD PROJECT *",
    );
    assert_eq!(categories.len(), 1);
    assert_eq!(text(&categories[0], "targets"), "kinds");
    assert_eq!(categories[0].values["open"], RuntimeValue::Bool(true));
    assert_eq!(
        text(&categories[0], "statement"),
        "CATEGORY stage TITLE \"Stage\" TARGETS kinds CARDINALITY single OPEN;\n\
         TAG stage draft TITLE \"Draft\";\n"
    );
}

#[test]
fn a_schema_description_filters_projects_and_reads_history() {
    let engine = RrflowMxStore::new();
    let first = commit_schema(&engine, SCHEMA, 1);
    commit_schema(&engine, "TABLE page document (who string REQUIRED);", 2);

    let page = rows(
        &engine,
        "FROM schema:table AT VALID 0 KNOWN HEAD WHERE model = \"document\" ORDER BY table PROJECT table, schema_revision",
    );
    assert_eq!(page.len(), 1, "the second revision has only one table");
    assert_eq!(page[0].values.len(), 2, "only the projected columns");
    assert_eq!(page[0].values["schema_revision"], RuntimeValue::Unsigned(2));

    let before = rows(
        &engine,
        &format!(
            "FROM schema:table AT VALID 0 KNOWN {first} WHERE model = \"document\" PROJECT table"
        ),
    );
    assert_eq!(
        before
            .iter()
            .map(|row| text(row, "table"))
            .collect::<Vec<_>>(),
        ["note", "page"],
        "KNOWN n describes the schema that was in force at n"
    );
}

#[test]
fn an_engram_with_no_schema_and_an_unknown_section_are_refused() {
    let engine = RrflowMxStore::new();
    let read = engine
        .runtime()
        .read_stamp(&ScopeId::new("instance:test").unwrap())
        .unwrap();
    let refused = StampedQueryPipeline::new(&engine, read)
        .unwrap()
        .run(
            &parse("FROM schema:table AT VALID 0 KNOWN HEAD PROJECT *").unwrap(),
            &Parameters::new(),
            &ExecutionBudget::default(),
        )
        .unwrap_err();
    assert!(
        refused.to_string().contains("no schema was visible"),
        "as every read of an engram with no schema is: {refused}"
    );
    let error = parse("FROM schema:index AT VALID 0 KNOWN HEAD PROJECT *").unwrap_err();
    assert!(error.message.contains("unknown schema section"), "{error}");
}

#[test]
fn a_schema_description_is_not_an_index_source() {
    let definition = rrflow_ql::IndexDefinition {
        id: rrflow_core::ProjectionId::new("schema-tables").unwrap(),
        source: Source::Schema {
            section: rrflow_ql::SchemaSection::Table,
        },
        fields: vec!["table".into()],
        unique: false,
        kind: rrflow_ql::IndexKind::Scalar,
        filters: Vec::new(),
    };
    assert!(definition
        .validate()
        .unwrap_err()
        .to_string()
        .contains("a schema description cannot be an index source"));
}
