use rrd_engine::{execute_traced_query, query_parameters_from_json, ExecutionBudget, Parameters};
use rrflow_core::{
    RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeProperties, RuntimePropertySchema,
    RuntimeRecord, RuntimeRecordSchema, RuntimeRef, RuntimeSchemaRegistry, RuntimeType,
    RuntimeValue, RuntimeValueType, ScopeId,
};
use rrflow_kv::{Repositories, RrflowKvStore, StorageEngine};
use rrflow_mx::RrflowMxStore;
use std::collections::BTreeMap;

fn scope() -> ScopeId {
    ScopeId::new("instance:query-trace").unwrap()
}

fn fixture<E: StorageEngine>(store: &E) {
    let mut registry = RuntimeSchemaRegistry::empty(1, "traced query fixture");
    registry
        .define_record_table(
            RuntimeType::new("document").unwrap(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: BTreeMap::from([
                    (
                        "status".into(),
                        RuntimePropertySchema::required(RuntimeValueType::String),
                    ),
                    (
                        "title".into(),
                        RuntimePropertySchema::required(RuntimeValueType::String),
                    ),
                ]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    store
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at: 10,
            actor: "fixture".into(),
            expected_cursor: 0,
            mutations: vec![
                RuntimeMutation::Schema { registry },
                RuntimeMutation::Record {
                    record: RuntimeRecord {
                        reference: RuntimeRef::new("document", "a").unwrap(),
                        valid_from: 1,
                        valid_to: None,
                        properties: RuntimeProperties::from([
                            (
                                "status".into(),
                                RuntimeValue::String("operator-secret".into()),
                            ),
                            ("title".into(), RuntimeValue::String("Alpha".into())),
                        ]),
                    },
                },
                RuntimeMutation::Record {
                    record: RuntimeRecord {
                        reference: RuntimeRef::new("document", "b").unwrap(),
                        valid_from: 1,
                        valid_to: None,
                        properties: RuntimeProperties::from([
                            ("status".into(), RuntimeValue::String("closed".into())),
                            ("title".into(), RuntimeValue::String("Beta".into())),
                        ]),
                    },
                },
            ],
        })
        .unwrap();
}

#[derive(Debug, PartialEq, Eq)]
struct TraceView {
    name: String,
    phase: String,
    boundary: String,
    outcome: String,
    trace_id: String,
    span_id: String,
    parent_span_id: Option<String>,
    attributes: RuntimeProperties,
    encoded: String,
}

fn trace_views<E: StorageEngine>(store: &E) -> Vec<TraceView> {
    store
        .runtime()
        .changes_since(0, usize::MAX, Some(&scope()))
        .unwrap()
        .changes
        .into_iter()
        .filter_map(|change| match change.mutation {
            RuntimeMutation::Event { event } if event.kind.as_str() == "runtime_trace" => {
                let string = |name: &str| match &event.properties[name] {
                    RuntimeValue::String(value) => value.clone(),
                    value => panic!("{name} had unexpected value {value:?}"),
                };
                let parent_span_id = event.properties.get("parent_span_id").map(|value| {
                    let RuntimeValue::String(value) = value else {
                        panic!("parent_span_id had unexpected value {value:?}")
                    };
                    value.clone()
                });
                let RuntimeValue::Map(attributes) = &event.properties["attributes"] else {
                    panic!("trace attributes had the wrong shape")
                };
                Some(TraceView {
                    name: string("name"),
                    phase: string("phase"),
                    boundary: string("boundary"),
                    outcome: string("outcome"),
                    trace_id: string("trace_id"),
                    span_id: string("span_id"),
                    parent_span_id,
                    attributes: attributes.clone(),
                    encoded: serde_json::to_string(&event).unwrap(),
                })
            }
            _ => None,
        })
        .collect()
}

fn parameters() -> Parameters {
    query_parameters_from_json(&serde_json::json!({"status":"operator-secret"})).unwrap()
}

/// Runs one statement over the two documents, known as `known` says, and gives
/// its answer with the trace events the store holds afterwards.
fn exercise<E: StorageEngine>(
    store: &E,
    known: &str,
) -> (rrd_engine::TracedQueryExecution, Vec<TraceView>) {
    let result = execute_traced_query(
        store,
        scope(),
        &format!("FROM record:document AT VALID 10 KNOWN {known} WHERE status = $status PROJECT id, title EXPLAIN CONTRACT"),
        &parameters(),
        &ExecutionBudget::default(),
        "operator:test",
        100,
    )
    .unwrap();
    (result, trace_views(store))
}

/// What a path of a read says of itself in the answer and in its trace.
struct ReadPath {
    name: &'static str,
    selected_versions: usize,
    validation: &'static str,
    values_decoded: u64,
}

/// The newest state is read from the table's two current copies, and the one
/// row that is returned from its version.
#[test]
fn a_traced_statement_over_the_newest_state_is_observer_safe_causal_and_equal_across_all_engines() {
    traced_statement_is_observer_safe_causal_and_equal_across_all_engines(
        "HEAD",
        |_| {},
        ReadPath {
            name: "current_rows_read",
            selected_versions: 1,
            validation: "authenticated_current_head",
            values_decoded: 18,
        },
    );
}

/// An earlier state is read from the versions of the table's rows. The row
/// written since is among the three that were read, and is left out.
#[test]
fn a_traced_statement_over_an_earlier_state_is_observer_safe_causal_and_equal_across_all_engines() {
    traced_statement_is_observer_safe_causal_and_equal_across_all_engines(
        "3",
        |store| {
            let later = RuntimeRecord {
                reference: RuntimeRef::new("document", "c").unwrap(),
                valid_from: 1,
                valid_to: None,
                properties: RuntimeProperties::from([
                    ("status".into(), RuntimeValue::String("closed".into())),
                    ("title".into(), RuntimeValue::String("Gamma".into())),
                ]),
            };
            store
                .runtime()
                .commit(&RuntimeCommit {
                    scope: scope(),
                    at: 20,
                    actor: "fixture".into(),
                    expected_cursor: 3,
                    mutations: vec![RuntimeMutation::Record { record: later }],
                })
                .unwrap();
        },
        ReadPath {
            name: "versioned_source_read",
            selected_versions: 3,
            validation: "authenticated_current_head",
            values_decoded: 14,
        },
    );
}

fn traced_statement_is_observer_safe_causal_and_equal_across_all_engines(
    known: &str,
    prepare: impl Fn(&dyn StorageEngine),
    path: ReadPath,
) {
    let memory = RrflowMxStore::new();
    let rrflow_kv_root = tempfile::tempdir().unwrap();
    let rrflow_kv = RrflowKvStore::open(rrflow_kv_root.path()).unwrap();
    fixture(&memory);
    fixture(&rrflow_kv);
    prepare(&memory);
    prepare(&rrflow_kv);
    let written = memory.runtime().cursor().unwrap();

    let (memory_result, memory_traces) = exercise(&memory, known);
    let (rrflow_kv_result, rrflow_kv_traces) = exercise(&rrflow_kv, known);
    assert_eq!(memory_result, rrflow_kv_result);
    assert_eq!(memory_result.execution.known_at_cursor, 3);
    assert_eq!(
        memory_result.execution.selected_versions,
        path.selected_versions
    );
    assert_eq!(memory_result.execution.returned_rows, 1);
    assert_eq!(
        memory_result.execution.batches[0].rows[0].identity,
        "record:document:a"
    );
    assert_eq!(memory.runtime().cursor().unwrap(), written + 11);

    let normalize_logical = |traces: &[TraceView]| {
        traces
            .iter()
            .filter(|trace| trace.name != "rrflow.storage.runtime_read")
            .map(|trace| {
                (
                    trace.name.clone(),
                    trace.phase.clone(),
                    trace.boundary.clone(),
                    trace.outcome.clone(),
                    trace.trace_id.clone(),
                    trace.span_id.clone(),
                    trace.parent_span_id.clone(),
                    trace.attributes.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        normalize_logical(&memory_traces),
        normalize_logical(&rrflow_kv_traces)
    );
    assert_eq!(
        memory_traces
            .iter()
            .map(|trace| (
                trace.name.as_str(),
                trace.phase.as_str(),
                trace.outcome.as_str()
            ))
            .collect::<Vec<_>>(),
        [
            ("rrflow.query.run", "start", "running"),
            ("rrflow.query.parse_bind", "start", "running"),
            ("rrflow.query.parse_bind", "finish", "ok"),
            ("rrflow.query.plan", "start", "running"),
            ("rrflow.query.plan", "finish", "ok"),
            ("rrflow.query.execute", "start", "running"),
            ("rrflow.storage.runtime_read", "start", "running"),
            ("rrflow.storage.runtime_read", "finish", "ok"),
            ("rrflow.query.execute", "finish", "ok"),
            ("rrflow.query.run", "finish", "ok"),
        ]
    );
    let root_span = &memory_traces[0].span_id;
    assert!(memory_traces
        .iter()
        .filter(|trace| {
            trace.name != "rrflow.query.run" && trace.name != "rrflow.storage.runtime_read"
        })
        .all(|trace| trace.parent_span_id.as_ref() == Some(root_span)));
    let execution_span = &memory_traces[5].span_id;
    assert!(memory_traces
        .iter()
        .filter(|trace| trace.name == "rrflow.storage.runtime_read")
        .all(|trace| trace.parent_span_id.as_ref() == Some(execution_span)));
    assert!(memory_traces
        .iter()
        .all(|trace| trace.trace_id == memory_traces[0].trace_id));
    assert!(memory_traces
        .iter()
        .all(|trace| !trace.encoded.contains("operator-secret")));
    assert_eq!(
        memory_traces[4].attributes["selected_paths"],
        RuntimeValue::List(vec![RuntimeValue::String(path.name.into())])
    );
    assert_eq!(
        memory_traces[8].attributes["returned_rows"],
        RuntimeValue::Unsigned(1)
    );
    assert_eq!(
        memory_traces[8].attributes["read_stamp_validation"],
        RuntimeValue::String(path.validation.into())
    );
    // Transaction-local proof reuse eliminates two backing decodes in this
    // fixed fixture. Trace events must report actual work, not the old count.
    for (result, traces) in [
        (&memory_result, &memory_traces),
        (&rrflow_kv_result, &rrflow_kv_traces),
    ] {
        assert_eq!(
            result.execution.read_evidence.values_decoded,
            path.values_decoded
        );
        for index in [7, 8] {
            assert_eq!(
                traces[index].attributes["read_values_decoded"],
                RuntimeValue::Unsigned(result.execution.read_evidence.values_decoded)
            );
        }
    }
    assert_eq!(
        memory_traces[7].attributes["backend"],
        RuntimeValue::String("rrflow_mx".into())
    );
    assert_eq!(
        rrflow_kv_traces[7].attributes["backend"],
        RuntimeValue::String("rrflow_kv".into())
    );
    assert_eq!(
        rrflow_kv_traces[7].attributes["physical_evidence"],
        RuntimeValue::String("rrflow_kv_counters".into())
    );
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("page_bytes_read_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("page_bytes_borrowed_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("page_bytes_allocated_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("segment_io_requested_mode"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("segment_io_mmap_reads_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("segment_io_bounded_reads_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("segment_io_bytes_read_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("segment_io_max_request_bytes"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("segment_io_peak_request_bytes"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("filter_checks_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("filter_negatives_delta"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("compaction_debt_segments"));
    assert!(rrflow_kv_traces[7]
        .attributes
        .contains_key("compaction_target_segment_bytes"));
    assert_eq!(
        rrflow_kv_traces[7].attributes["read_stamp_validation"],
        RuntimeValue::String(path.validation.into())
    );
}

#[test]
fn parse_and_budget_failures_finish_the_active_tree_with_typed_evidence() {
    let parse_store = RrflowMxStore::new();
    fixture(&parse_store);
    let error = execute_traced_query(
        &parse_store,
        scope(),
        "this is not rrflowQL and contains operator-secret",
        &Parameters::new(),
        &ExecutionBudget::default(),
        "operator:test",
        100,
    )
    .unwrap_err();
    assert!(error.to_string().contains("query parse error"));
    let parse_traces = trace_views(&parse_store);
    assert_eq!(parse_traces.len(), 4);
    assert_eq!(parse_traces[2].outcome, "error");
    assert_eq!(
        parse_traces[2].attributes["error_class"],
        RuntimeValue::String("parse".into())
    );
    assert_eq!(parse_traces[3].name, "rrflow.query.run");
    assert!(parse_traces
        .iter()
        .all(|trace| !trace.encoded.contains("operator-secret")));

    let budget_store = RrflowMxStore::new();
    fixture(&budget_store);
    let budget = ExecutionBudget {
        max_input_rows: 1,
        ..ExecutionBudget::default()
    };
    let error = execute_traced_query(
        &budget_store,
        scope(),
        "FROM record:document AT VALID 10 KNOWN HEAD PROJECT id",
        &Parameters::new(),
        &budget,
        "operator:test",
        100,
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("more input rows than the 1 its budget allows"),
        "unexpected budget failure: {error}"
    );
    let budget_traces = trace_views(&budget_store);
    assert_eq!(budget_traces.len(), 10);
    assert_eq!(budget_traces[7].outcome, "denied");
    assert_eq!(budget_traces[8].outcome, "denied");
    assert_eq!(budget_traces[9].outcome, "denied");
    assert_eq!(
        budget_traces[7].attributes["error_class"],
        RuntimeValue::String("budget".into())
    );
}

#[test]
fn json_parameters_are_scalar_bounded_and_unambiguous() {
    let parameters = query_parameters_from_json(&serde_json::json!({
        "null": null,
        "bool": true,
        "signed": -1,
        "unsigned": 1,
        "string": "one"
    }))
    .unwrap();
    assert_eq!(parameters["null"], RuntimeValue::Null);
    assert_eq!(parameters["bool"], RuntimeValue::Bool(true));
    assert_eq!(parameters["signed"], RuntimeValue::Integer(-1));
    assert_eq!(parameters["unsigned"], RuntimeValue::Unsigned(1));
    assert_eq!(parameters["string"], RuntimeValue::String("one".into()));
    assert!(query_parameters_from_json(&serde_json::json!({"nested": [1]})).is_err());
}
