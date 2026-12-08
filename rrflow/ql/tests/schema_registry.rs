//! Catalogue rules of the schema type set: the table map is required and never
//! inferred, and one table cannot change model family. rrflowQL owns schema,
//! so these checks of the shared types are kept with its tests.

use rrflow_core::*;

#[test]
fn canonical_table_map_is_required_and_never_inferred() {
    let prompt = RuntimeType::new("prompt").unwrap();
    let mut registry = RuntimeSchemaRegistry::empty(1, "reject missing table authority");
    registry
        .records
        .insert(prompt, RuntimeRecordSchema::default());

    assert!(registry
        .validate()
        .unwrap_err()
        .to_string()
        .contains("table"));
}

#[test]
fn serialized_schema_cannot_omit_the_canonical_table_map() {
    let serialized = serde_json::json!({
        "revision": 1,
        "migration": "reject omitted table authority",
        "records": {
            "prompt": {}
        },
        "relations": {},
        "events": {}
    });

    assert!(serde_json::from_value::<RuntimeSchemaRegistry>(serialized).is_err());
}

#[test]
fn paired_table_authoring_rejects_cross_family_reclassification() {
    let kind = RuntimeType::new("shared").unwrap();
    let mut registry = RuntimeSchemaRegistry::empty(1, "reject family reclassification");
    registry
        .define_record_table(
            kind.clone(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema::default(),
        )
        .unwrap();

    assert!(registry
        .define_relation_table(kind.clone(), RuntimeRelationSchema::default())
        .is_err());
    assert!(registry
        .define_event_table(
            kind,
            RuntimeLogicalModel::Event,
            RuntimeEventSchema::default(),
        )
        .is_err());
    assert!(registry
        .define_record_table(
            RuntimeType::new("vector").unwrap(),
            RuntimeLogicalModel::Vector,
            RuntimeRecordSchema::default(),
        )
        .is_err());
}

#[test]
fn one_catalogue_names_every_logical_model_and_schema_mode() {
    let mut registry = RuntimeSchemaRegistry::empty(1, "freeze unified catalogue");
    let models = [
        ("documents", RuntimeLogicalModel::Document),
        ("rows", RuntimeLogicalModel::Relational),
        ("nodes", RuntimeLogicalModel::GraphNode),
        ("edges", RuntimeLogicalModel::GraphRelation),
        ("entries", RuntimeLogicalModel::KeyValue),
        ("vectors", RuntimeLogicalModel::Vector),
        ("events", RuntimeLogicalModel::Event),
        ("samples", RuntimeLogicalModel::TimeSeries),
        ("places", RuntimeLogicalModel::Geo),
        ("objects", RuntimeLogicalModel::Object),
        ("claims", RuntimeLogicalModel::ReasoningClaim),
        ("reasoning", RuntimeLogicalModel::ReasoningRecord),
        ("reasoning_events", RuntimeLogicalModel::ReasoningEvent),
        ("lifecycles", RuntimeLogicalModel::LifecycleRecord),
        ("lifecycle_events", RuntimeLogicalModel::LifecycleEvent),
    ];
    for (kind, model) in models {
        registry.tables.insert(
            RuntimeType::new(kind).unwrap(),
            RuntimeTableSchema::schemaless(model),
        );
    }
    registry.validate().unwrap();
    assert_eq!(registry.catalogue_tables().unwrap().len(), models.len());
    assert_eq!(
        registry.tables[&RuntimeType::new("documents").unwrap()].mode,
        RuntimeSchemaMode::Schemaless
    );
}

#[test]
fn strict_and_schemaless_or_conflicting_model_families_cannot_be_confused() {
    let prompt = RuntimeType::new("prompt").unwrap();
    let mut registry = RuntimeSchemaRegistry::empty(1, "reject ambiguous schema");
    registry
        .records
        .insert(prompt.clone(), RuntimeRecordSchema::default());
    registry.tables.insert(
        prompt.clone(),
        RuntimeTableSchema::schemaless(RuntimeLogicalModel::Document),
    );
    assert!(registry
        .validate()
        .unwrap_err()
        .to_string()
        .contains("schemaless"));

    registry.tables.insert(
        prompt,
        RuntimeTableSchema::strict(RuntimeLogicalModel::GraphRelation),
    );
    assert!(registry
        .validate()
        .unwrap_err()
        .to_string()
        .contains("not Record"));
}
