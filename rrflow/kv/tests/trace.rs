use rrflow_core::{
    RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeProperties, RuntimeSchemaRegistry,
    RuntimeTraceEvent, RuntimeType, RuntimeValue, ScopeId, SpanId, TraceAttribute, TraceBoundary,
    TraceDataClass, TraceId, TraceLink, TraceOperation, TraceOutcome,
};
use rrflow_kv::{Repositories, RrflowKvStore, StorageEngine};
use rrflow_mx::RrflowMxStore;

fn trace_id() -> TraceId {
    TraceId::new("0123456789abcdef0123456789abcdef").unwrap()
}

fn span_id() -> SpanId {
    SpanId::new("0123456789abcdef").unwrap()
}

fn exercise(engine: &dyn StorageEngine) -> Vec<Vec<u8>> {
    let scope = ScopeId::new("instance:trace-differential").unwrap();
    let mut schema = RuntimeSchemaRegistry::empty(1, "install persisted runtime tracing");
    schema
        .define_event_table(
            RuntimeType::new("runtime_trace").unwrap(),
            RuntimeLogicalModel::Event,
            RuntimeTraceEvent::event_schema(),
        )
        .unwrap();

    let start = RuntimeTraceEvent::start(
        trace_id(),
        span_id(),
        None,
        TraceBoundary::Adapter,
        TraceOperation::AdapterInvoke,
        1_000,
        TraceDataClass::Operator,
        vec![TraceLink::Source {
            source_kind: "operator_knowledge".into(),
            source_id: "pgvector:trace-differential".into(),
            source_revision: "postgres-lsn:0/16B6C50".into(),
        }],
        RuntimeProperties::from([(
            TraceAttribute::InputItems.into(),
            RuntimeValue::Unsigned(10),
        )]),
    )
    .unwrap();
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope.clone(),
            at: 1_000,
            actor: "adapter:pgvector".into(),
            expected_cursor: 0,
            mutations: vec![
                RuntimeMutation::Schema { registry: schema },
                RuntimeMutation::Event {
                    event: start.into_runtime_event().unwrap(),
                },
            ],
        })
        .unwrap();

    let finish = RuntimeTraceEvent::finish(
        trace_id(),
        span_id(),
        None,
        TraceBoundary::Adapter,
        TraceOperation::AdapterInvoke,
        1_001,
        840,
        TraceOutcome::Ok,
        TraceDataClass::Operator,
        vec![TraceLink::Source {
            source_kind: "operator_knowledge".into(),
            source_id: "pgvector:trace-differential".into(),
            source_revision: "postgres-lsn:0/16B6C50".into(),
        }],
        RuntimeProperties::from([(
            TraceAttribute::OutputItems.into(),
            RuntimeValue::Unsigned(7),
        )]),
    )
    .unwrap();
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope.clone(),
            at: 1_001,
            actor: "adapter:pgvector".into(),
            expected_cursor: 2,
            mutations: vec![RuntimeMutation::Event {
                event: finish.into_runtime_event().unwrap(),
            }],
        })
        .unwrap();

    let page = engine.runtime().changes_since(0, 10, Some(&scope)).unwrap();
    assert_eq!(page.head_cursor, 3);
    assert_eq!(page.changes.len(), 3);
    assert!(page.changes.iter().all(|change| change.verify_digest()));
    page.changes
        .into_iter()
        .map(|change| serde_json::to_vec(&change.mutation).unwrap())
        .collect()
}

#[test]
fn persisted_trace_events_are_identical_across_storage_profiles() {
    let memory = RrflowMxStore::new();
    let rrflow_kv_root = tempfile::tempdir().unwrap();
    let rrflow_kv = RrflowKvStore::open(rrflow_kv_root.path()).unwrap();

    let expected = exercise(&memory);
    assert_eq!(exercise(&rrflow_kv), expected);
}
