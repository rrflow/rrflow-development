use std::collections::BTreeMap;

use rrd_contract::{
    CanonicalId, DataLogicalModel, DataReference, DataSchema, DataTarget, DataVectorValue,
    TransactionMutation,
};
use rrflow_core::RuntimeMutation;

/// One domain tree, one category and a kind placed and tagged in it, a strict
/// document table and a schemaless vector table, all in rrflowQL.
const ORGANISED_CATALOGUE: &str = "\
DOMAIN knowledge TITLE \"Knowledge\" DESCRIPTION \"What the project knows\";
DOMAIN articles TITLE \"Articles\" PARENT knowledge;
CATEGORY lifecycle TITLE \"Lifecycle\" TARGETS kinds_and_records CARDINALITY single OPEN;
TAG lifecycle active TITLE \"Active\";
TABLE document document (title string REQUIRED);
TABLE embedding vector SCHEMALESS;
KIND document IN DOMAIN articles;
COLLECTION article-text IN DOMAIN articles;
KIND document TAG lifecycle active;
";

#[test]
fn wire_and_canonical_catalogues_round_trip_without_losing_model_or_mode() {
    let session = rrd_contract::CorrelationId::new("session-catalogue").unwrap();
    let wire = TransactionMutation::PutSchema {
        schema: DataSchema {
            revision: 7,
            migration: "round-trip unified catalogue".into(),
            statements: ORGANISED_CATALOGUE.into(),
        },
    };
    let RuntimeMutation::Schema { registry } =
        super::super::public_runtime_mutation(&wire, &session).unwrap()
    else {
        unreachable!()
    };
    registry.validate().unwrap();
    assert_eq!(registry.revision, 7);
    assert_eq!(registry.organisation.kind_tags.len(), 1);

    let raised = super::super::public_data_mutation(&RuntimeMutation::Schema {
        registry: registry.clone(),
    })
    .unwrap();
    let TransactionMutation::PutSchema { schema } = &raised else {
        unreachable!()
    };
    assert_eq!(schema.statements, rrflow_ql::schema_text(&registry));
    let RuntimeMutation::Schema { registry: again } =
        super::super::public_runtime_mutation(&raised, &session).unwrap()
    else {
        unreachable!()
    };
    assert_eq!(again, registry);
}

#[test]
fn public_event_retirement_round_trips_through_the_cursor_typed_canonical_target() {
    let public = TransactionMutation::RetireData {
        model: DataLogicalModel::Event,
        target: DataTarget::Event {
            kind: CanonicalId::new("observed").unwrap(),
            cursor: 17,
        },
        effective_at: 1_000,
    };
    let canonical = super::super::public_runtime_mutation(
        &public,
        &rrd_contract::CorrelationId::new("session-catalogue").unwrap(),
    )
    .unwrap();
    assert_eq!(
        super::super::public_data_mutation(&canonical).unwrap(),
        public
    );
}

#[test]
fn public_vector_round_trip_preserves_its_named_collection_address() {
    let public = TransactionMutation::PutVector {
        reference: DataReference {
            kind: CanonicalId::new("embedding").unwrap(),
            id: CanonicalId::new("alpha").unwrap(),
        },
        subject: DataReference {
            kind: CanonicalId::new("document").unwrap(),
            id: CanonicalId::new("alpha").unwrap(),
        },
        collection_id: CanonicalId::new("documents").unwrap(),
        vector_name: CanonicalId::new("body").unwrap(),
        field: CanonicalId::new("body-embedding").unwrap(),
        valid_from: 1_000,
        valid_to: None,
        value: DataVectorValue::Dense {
            values: vec![1.0, 0.0],
        },
        provenance: None,
        properties: BTreeMap::new(),
    };
    let canonical = super::super::public_runtime_mutation(
        &public,
        &rrd_contract::CorrelationId::new("session-vector-address").unwrap(),
    )
    .unwrap();
    assert_eq!(
        super::super::public_data_mutation(&canonical).unwrap(),
        public
    );
}
