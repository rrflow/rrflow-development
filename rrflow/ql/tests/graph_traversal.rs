//! E-01 acceptance: directed, typed, depth-bounded traversal equals the exact
//! graph oracle, and its physical evidence follows the visited edges rather
//! than the engram.
//!
//! The oracle is the breadth-first scan of every relation of the traversed
//! type, in relation-reference order, over the complete authenticated change
//! log. It shares no code with the native adjacency reader.

use rrflow_kv::Repositories;
#[path = "graph_traversal/patterns.rs"]
mod patterns;
#[path = "query/transactions.rs"]
mod transactions;

use rrflow_core::{
    ReadStamp, RuntimeChange, RuntimeCommit, RuntimeLogicalModel, RuntimeMutation,
    RuntimeProperties, RuntimeRecord, RuntimeRecordSchema, RuntimeRef, RuntimeRelation,
    RuntimeRelationSchema, RuntimeRetirement, RuntimeSchemaRegistry, RuntimeType, RuntimeValue,
    ScopeId,
};
use rrflow_kv::{
    RrflowKvStore, RuntimeReadAccessPath, RuntimeReadBudget, RuntimeVersionedSource, SnapshotStore,
    StorageEngine,
};
use rrflow_mx::RrflowMxStore;
use rrflow_ql::{
    parse, ExecutionBudget, Parameters, PhysicalOperator, QueryExecution, StampedQueryPipeline,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const NODES: usize = 10;
const ACTOR: &str = "test:graph-traversal";

type Rows = BTreeMap<String, BTreeMap<String, RuntimeValue>>;

#[test]
fn mixed_kind_traversal_paths_preserve_component_boundaries_after_reopen() {
    let root = tempfile::tempdir().unwrap();
    let store = RrflowKvStore::open(root.path()).unwrap();
    let mut registry = RuntimeSchemaRegistry::empty(1, "identity traversal");
    for kind in ["node", "a-b", "a"] {
        registry
            .define_record_table(
                RuntimeType::new(kind).unwrap(),
                RuntimeLogicalModel::Relational,
                RuntimeRecordSchema::default(),
            )
            .unwrap();
    }
    registry
        .define_relation_table(
            RuntimeType::new("link").unwrap(),
            RuntimeRelationSchema {
                from: BTreeSet::from([RuntimeType::new("node").unwrap()]),
                to: BTreeSet::from([
                    RuntimeType::new("a-b").unwrap(),
                    RuntimeType::new("a").unwrap(),
                ]),
                ..RuntimeRelationSchema::default()
            },
        )
        .unwrap();
    let start = RuntimeRef::new("node", "root").unwrap();
    let left = RuntimeRef::new("a-b", "c").unwrap();
    // An event identity holds the one colon an identifier can, so a path has to escape it.
    let right = RuntimeRef::event(RuntimeType::new("a").unwrap(), 9);
    let mut mutations = vec![RuntimeMutation::Schema { registry }];
    mutations.extend(
        [start.clone(), left.clone(), right.clone()]
            .into_iter()
            .map(|reference| RuntimeMutation::Record {
                record: RuntimeRecord {
                    reference,
                    valid_from: 10,
                    valid_to: None,
                    properties: RuntimeProperties::new(),
                },
            }),
    );
    mutations.extend([left, right].into_iter().enumerate().map(|(i, to)| {
        RuntimeMutation::Relation {
            relation: RuntimeRelation {
                reference: RuntimeRef::new("link", format!("edge-{i}")).unwrap(),
                from: start.clone(),
                to,
                valid_from: 10,
                valid_to: None,
                properties: RuntimeProperties::new(),
            },
        }
    }));
    commit(&store, 1, mutations);
    let query = "FROM traverse:link START node:root DIRECTION OUTGOING DEPTH 1 AT VALID 100 KNOWN HEAD PROJECT node_kind, node_id, path";
    let evaluate = |store: &RrflowKvStore| {
        let read = store.runtime().read_stamp(&scope()).unwrap();
        rows(&run(store, &read, query))
            .into_values()
            .map(|row| row["path"].clone())
            .collect::<Vec<_>>()
    };
    let paths = evaluate(&store);
    assert_eq!(paths.len(), 2);
    assert!(paths.contains(&RuntimeValue::List(vec![
        RuntimeValue::String("node:root".into()),
        RuntimeValue::String("a-b:c".into())
    ])));
    assert!(paths.contains(&RuntimeValue::List(vec![
        RuntimeValue::String("node:root".into()),
        RuntimeValue::String("a:cursor%3A9".into())
    ])));
    drop(store);
    let store = RrflowKvStore::open(root.path()).unwrap();
    assert_eq!(evaluate(&store), paths);
}

fn scope() -> ScopeId {
    ScopeId::new("project:graph-traversal").unwrap()
}

fn kind(name: &str) -> RuntimeType {
    RuntimeType::new(name).unwrap()
}

fn node(id: &str) -> RuntimeRef {
    RuntimeRef::new("node", id).unwrap()
}

/// Deterministic xorshift64* stream; seeds make every corpus reproducible.
struct Stream(u64);

impl Stream {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

fn schema() -> RuntimeSchemaRegistry {
    let mut registry = RuntimeSchemaRegistry::empty(1, "graph traversal oracle");
    registry
        .define_record_table(
            kind("node"),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema::default(),
        )
        .unwrap();
    for relation in ["link", "other"] {
        registry
            .define_relation_table(
                kind(relation),
                RuntimeRelationSchema {
                    from: BTreeSet::from([kind("node")]),
                    to: BTreeSet::from([kind("node")]),
                    on_delete_from: Some(rrflow_core::RuntimeReferentialAction::Cascade),
                    on_delete_to: Some(rrflow_core::RuntimeReferentialAction::Cascade),
                    allow_additional_properties: true,
                    ..RuntimeRelationSchema::default()
                },
            )
            .unwrap();
    }
    registry
}

fn record(id: &str, valid_to: Option<u64>) -> RuntimeMutation {
    RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: node(id),
            valid_from: 0,
            valid_to,
            properties: RuntimeProperties::new(),
        },
    }
}

fn commit<E: StorageEngine>(engine: &E, at: u64, mutations: Vec<RuntimeMutation>) -> u64 {
    transactions::publish(
        engine,
        RuntimeCommit {
            scope: scope(),
            at,
            actor: ACTOR.into(),
            expected_cursor: engine.runtime().cursor().unwrap(),
            mutations,
        },
    )
    .last_cursor
}

/// A seeded temporal graph: two relation types, self-loops, bounded and
/// open validity, revisions that move endpoints or valid time backwards,
/// retirements, re-puts after retirement, and node records that expire or
/// are retired. Returns the commit cursors in order.
fn commit_random_graph<E: StorageEngine>(engine: &E, seed: u64) -> Vec<u64> {
    let mut stream = Stream(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut nodes = vec![RuntimeMutation::Schema { registry: schema() }];
    let mut node_valid_to = BTreeMap::new();
    for index in 0..NODES {
        let valid_to = stream.chance(20).then(|| 100 + stream.below(200));
        node_valid_to.insert(node(&format!("n{index}")), valid_to);
        nodes.push(record(&format!("n{index}"), valid_to));
    }
    let mut cursors = vec![commit(engine, 1, nodes)];
    // Every proposed edge must fit within both endpoint lifetimes.
    let fit = |relation: &mut RuntimeRelation| {
        if let Some(end) = [node_valid_to[&relation.from], node_valid_to[&relation.to]]
            .into_iter()
            .flatten()
            .min()
        {
            relation.valid_from = relation.valid_from.min(end - 1);
            relation.valid_to = Some(relation.valid_to.unwrap_or(end).min(end));
        }
    };
    // Current relation per identity, plus the greatest valid_from it has had.
    let mut current = BTreeMap::<RuntimeRef, (RuntimeRelation, u64)>::new();
    let mut retired = Vec::<(RuntimeRef, u64)>::new();
    let mut next_id = 0_u64;
    for round in 0..8_u64 {
        let mut mutations = Vec::new();
        let mut touched = BTreeSet::new();
        for _ in 0..(3 + stream.below(6)) {
            let action = stream.below(100);
            if action < 25 && !current.is_empty() {
                // Revise an existing relation: move endpoints and valid time.
                let index = usize::try_from(stream.below(current.len() as u64)).unwrap();
                let reference = current.keys().nth(index).unwrap().clone();
                if !touched.insert(reference.clone()) {
                    continue;
                }
                let (mut relation, mut greatest) = current[&reference].clone();
                relation.from = node(&format!("n{}", stream.below(NODES as u64)));
                relation.to = node(&format!("n{}", stream.below(NODES as u64)));
                relation.valid_from = stream.below(300);
                relation.valid_to = stream
                    .chance(20)
                    .then(|| relation.valid_from + 1 + stream.below(150));
                fit(&mut relation);
                greatest = greatest.max(relation.valid_from);
                mutations.push(RuntimeMutation::Relation {
                    relation: relation.clone(),
                });
                current.insert(reference, (relation, greatest));
            } else if action < 40 && !current.is_empty() {
                // Retire a relation whose current version is open-ended.
                let index = usize::try_from(stream.below(current.len() as u64)).unwrap();
                let reference = current.keys().nth(index).unwrap().clone();
                let (relation, greatest) = current[&reference].clone();
                if relation.valid_to.is_some() || !touched.insert(reference.clone()) {
                    continue;
                }
                mutations.push(RuntimeMutation::Retire {
                    retirement: RuntimeRetirement {
                        model: RuntimeLogicalModel::GraphRelation,
                        reference: reference.clone(),
                        effective_at: greatest + 1 + stream.below(50),
                    },
                });
                current.remove(&reference);
                retired.push((reference, greatest));
            } else if action < 48 && !retired.is_empty() {
                // Re-put a retired identity with fresh endpoints.
                let index = usize::try_from(stream.below(retired.len() as u64)).unwrap();
                let (reference, greatest) = retired.remove(index);
                if !touched.insert(reference.clone()) {
                    retired.push((reference, greatest));
                    continue;
                }
                let mut relation = RuntimeRelation {
                    reference: reference.clone(),
                    from: node(&format!("n{}", stream.below(NODES as u64))),
                    to: node(&format!("n{}", stream.below(NODES as u64))),
                    valid_from: stream.below(300),
                    valid_to: None,
                    properties: RuntimeProperties::new(),
                };
                fit(&mut relation);
                let greatest = greatest.max(relation.valid_from);
                mutations.push(RuntimeMutation::Relation {
                    relation: relation.clone(),
                });
                current.insert(reference, (relation, greatest));
            } else {
                let relation_kind = if stream.chance(80) { "link" } else { "other" };
                let from = stream.below(NODES as u64);
                let to = if stream.chance(10) {
                    from
                } else {
                    stream.below(NODES as u64)
                };
                let valid_from = stream.below(300);
                let mut relation = RuntimeRelation {
                    reference: RuntimeRef::new(relation_kind, format!("r{next_id}")).unwrap(),
                    from: node(&format!("n{from}")),
                    to: node(&format!("n{to}")),
                    valid_from,
                    valid_to: stream
                        .chance(20)
                        .then(|| valid_from + 1 + stream.below(150)),
                    properties: RuntimeProperties::new(),
                };
                fit(&mut relation);
                next_id += 1;
                touched.insert(relation.reference.clone());
                mutations.push(RuntimeMutation::Relation {
                    relation: relation.clone(),
                });
                let valid_from = relation.valid_from;
                current.insert(relation.reference.clone(), (relation, valid_from));
            }
        }
        if !mutations.is_empty() {
            cursors.push(commit(engine, 10 + round, mutations));
        }
    }
    let mut retirements = Vec::new();
    for (reference, valid_to) in &node_valid_to {
        if valid_to.is_none() && stream.chance(25) {
            retirements.push(RuntimeMutation::Retire {
                retirement: RuntimeRetirement {
                    model: RuntimeLogicalModel::Relational,
                    reference: reference.clone(),
                    effective_at: 150 + stream.below(200),
                },
            });
        }
    }
    if !retirements.is_empty() {
        cursors.push(commit(engine, 100, retirements));
    }
    cursors
}

/// The pre-adjacency semantics, restated independently: replay every
/// version in cursor order, keep what is valid at `valid_at`, then scan all
/// relations of the type for each dequeued node.
#[allow(clippy::too_many_arguments)]
fn oracle_rows(
    log: &[RuntimeChange],
    relation_kind: &RuntimeType,
    start: &RuntimeRef,
    direction: &str,
    max_depth: u16,
    valid_at: u64,
    known_at: u64,
) -> Rows {
    let mut records = BTreeMap::<RuntimeRef, RuntimeRecord>::new();
    let mut relations = BTreeMap::<RuntimeRef, RuntimeRelation>::new();
    for change in log.iter().filter(|change| change.cursor <= known_at) {
        match &change.mutation {
            RuntimeMutation::Record { record } if record.valid_from <= valid_at => {
                records.insert(record.reference.clone(), record.clone());
            }
            RuntimeMutation::Relation { relation } if relation.valid_from <= valid_at => {
                relations.insert(relation.reference.clone(), relation.clone());
            }
            RuntimeMutation::Retire { retirement } if retirement.effective_at <= valid_at => {
                if retirement.model.is_record_like() {
                    records.remove(&retirement.reference);
                } else if retirement.model == RuntimeLogicalModel::GraphRelation {
                    relations.remove(&retirement.reference);
                }
            }
            _ => {}
        }
    }
    let valid = |valid_to: Option<u64>| valid_to.is_none_or(|end| valid_at < end);
    if !records
        .get(start)
        .is_some_and(|record| valid(record.valid_to))
    {
        return Rows::new();
    }
    let relations = relations
        .into_values()
        .filter(|relation| &relation.reference.kind == relation_kind && valid(relation.valid_to))
        .collect::<Vec<_>>();
    let text = |value: String| RuntimeValue::String(value);
    let mut visited = BTreeSet::from([start.clone()]);
    let mut queue = VecDeque::from([(start.clone(), 0_u16, vec![start.clone()])]);
    let mut rows = Rows::new();
    while let Some((current, depth, path)) = queue.pop_front() {
        if depth >= max_depth {
            continue;
        }
        for relation in &relations {
            let next = match direction {
                "OUTGOING" if relation.from == current => &relation.to,
                "INCOMING" if relation.to == current => &relation.from,
                "BOTH" if relation.from == current => &relation.to,
                "BOTH" if relation.to == current => &relation.from,
                _ => continue,
            };
            if !visited.insert(next.clone()) {
                continue;
            }
            let mut path = path.clone();
            path.push(next.clone());
            let values = BTreeMap::from([
                ("depth".into(), RuntimeValue::Unsigned(u64::from(depth + 1))),
                ("node_kind".into(), text(next.kind.to_string())),
                ("node_id".into(), text(next.id.to_string())),
                (
                    "relation_kind".into(),
                    text(relation.reference.kind.to_string()),
                ),
                (
                    "relation_id".into(),
                    text(relation.reference.id.to_string()),
                ),
                ("from_kind".into(), text(relation.from.kind.to_string())),
                ("from_id".into(), text(relation.from.id.to_string())),
                ("to_kind".into(), text(relation.to.kind.to_string())),
                ("to_id".into(), text(relation.to.id.to_string())),
                (
                    "path".into(),
                    RuntimeValue::List(
                        path.iter()
                            .map(|node| text(format!("{}:{}", node.kind, node.id)))
                            .collect(),
                    ),
                ),
            ]);
            rows.insert(
                format!(
                    "traversal:{relation_kind}:{}:{}:{}:{}:{}:{}",
                    start.kind,
                    start.id,
                    depth + 1,
                    relation.reference.id,
                    next.kind,
                    next.id
                ),
                values,
            );
            queue.push_back((next.clone(), depth + 1, path));
        }
    }
    rows
}

fn run<E: StorageEngine>(engine: &E, read: &ReadStamp, text: &str) -> QueryExecution {
    let query = parse(text).unwrap();
    let snapshot = SnapshotStore::capture(engine).unwrap();
    let run = StampedQueryPipeline::new(&snapshot, &read.scope, 100)
        .unwrap()
        .run(&query, &Parameters::new(), &ExecutionBudget::default())
        .unwrap_or_else(|error| panic!("{text}: {error}"));
    assert!(
        matches!(
            run.plan.operators.as_slice(),
            [
                PhysicalOperator::AdjacencyTraversal { .. },
                PhysicalOperator::DataFusionEvaluate
            ]
        ),
        "{text}"
    );
    run.execution
}

fn rows(execution: &QueryExecution) -> Rows {
    execution
        .batches
        .iter()
        .flat_map(|batch| &batch.rows)
        .map(|row| (row.identity.clone(), row.values.clone()))
        .collect()
}

#[test]
fn quoted_digest_start_reaches_the_persisted_graph_after_reopen() {
    let root = tempfile::tempdir().unwrap();
    let start = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
    let query = format!("FROM traverse:link START node:\"{start}\" DIRECTION OUTGOING DEPTH 1 AT VALID 10 KNOWN HEAD PROJECT node_id, depth");
    {
        let engine = RrflowKvStore::open(root.path()).unwrap();
        commit(
            &engine,
            1,
            vec![
                RuntimeMutation::Schema { registry: schema() },
                record(start, None),
                record("child", None),
                RuntimeMutation::Relation {
                    relation: RuntimeRelation {
                        reference: RuntimeRef::new("link", "edge").unwrap(),
                        from: node(start),
                        to: node("child"),
                        valid_from: 0,
                        valid_to: None,
                        properties: RuntimeProperties::new(),
                    },
                },
            ],
        );
        let read = engine.runtime().read_stamp(&scope()).unwrap();
        let values = rows(&run(&engine, &read, &query));
        assert_eq!(values.len(), 1);
        assert_eq!(
            values.values().next().unwrap()["node_id"],
            RuntimeValue::String("child".into())
        );
    }
    let reopened = RrflowKvStore::open(root.path()).unwrap();
    let read = reopened.runtime().read_stamp(&scope()).unwrap();
    let values = rows(&run(&reopened, &read, &query));
    assert_eq!(values.len(), 1);
    assert_eq!(
        values.values().next().unwrap()["node_id"],
        RuntimeValue::String("child".into())
    );
}

fn exercise<E: StorageEngine>(engine: &E, seed: u64) -> Vec<QueryExecution> {
    let cursors = commit_random_graph(engine, seed);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let middle = cursors[cursors.len() / 2];
    let mut executions = Vec::new();
    let mut non_empty = 0;
    for start in ["n0", "n1", "n2", "n3", "absent"] {
        for direction in ["OUTGOING", "INCOMING", "BOTH"] {
            for depth in [1_u16, 2, 4] {
                for valid_at in [0_u64, 120, 260, 500] {
                    for (known, known_at) in [
                        ("HEAD".to_owned(), head.commit_cursor),
                        (middle.to_string(), middle),
                    ] {
                        let text = format!(
                            "FROM traverse:link START node:{start} DIRECTION {direction} DEPTH {depth} AT VALID {valid_at} KNOWN {known} PROJECT *"
                        );
                        let execution = run(engine, &head, &text);
                        let expected = oracle_rows(
                            &log,
                            &kind("link"),
                            &node(start),
                            direction,
                            depth,
                            valid_at,
                            known_at,
                        );
                        assert_eq!(rows(&execution), expected, "seed {seed}: {text}");
                        non_empty += usize::from(!expected.is_empty());
                        executions.push(execution);
                    }
                }
            }
        }
    }
    assert!(
        non_empty > 0,
        "seed {seed} produced no reachable neighbourhood"
    );
    executions
}

#[test]
fn native_traversal_matches_the_exact_graph_oracle_on_every_engine() {
    for seed in 1..=4 {
        exercise(&RrflowMxStore::new(), seed);
    }
    let memory = exercise(&RrflowMxStore::new(), 5);
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    let durable = exercise(&kv, 5);
    assert_eq!(memory, durable);
}

fn active_nodes(log: &[RuntimeChange], valid_at: u64, known_at: u64) -> BTreeSet<String> {
    let mut records = BTreeMap::<RuntimeRef, RuntimeRecord>::new();
    for change in log.iter().filter(|change| change.cursor <= known_at) {
        match &change.mutation {
            RuntimeMutation::Record { record } if record.valid_from <= valid_at => {
                records.insert(record.reference.clone(), record.clone());
            }
            RuntimeMutation::Retire { retirement }
                if retirement.model.is_record_like() && retirement.effective_at <= valid_at =>
            {
                records.remove(&retirement.reference);
            }
            _ => {}
        }
    }
    records
        .into_values()
        .filter(|record| record.valid_to.is_none_or(|end| valid_at < end))
        .map(|record| record.reference.id.to_string())
        .collect()
}

/// A traversal on either side of an exact join shares one read with the
/// joined record family; the family range covers every record identity the
/// traversal would otherwise request.
#[test]
fn traversal_joins_expand_beside_static_family_ranges() {
    let engine = RrflowMxStore::new();
    commit_random_graph(&engine, 7);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let mut joined_rows = 0;
    for start in ["n0", "n1", "n2"] {
        for valid_at in [120_u64, 260] {
            let traversal = format!("traverse:link START node:{start} DIRECTION BOTH DEPTH 3");
            let oracle = oracle_rows(
                &log,
                &kind("link"),
                &node(start),
                "BOTH",
                3,
                valid_at,
                head.commit_cursor,
            );
            let nodes = active_nodes(&log, valid_at, head.commit_cursor);
            for traversal_left in [true, false] {
                let text = if traversal_left {
                    format!("FROM {traversal} JOIN record:node ON node_id = id AT VALID {valid_at} KNOWN HEAD PROJECT *")
                } else {
                    format!("FROM record:node JOIN {traversal} ON id = node_id AT VALID {valid_at} KNOWN HEAD PROJECT *")
                };
                let execution = run(&engine, &head, &text);
                let mut expected = BTreeMap::new();
                for (identity, values) in &oracle {
                    let RuntimeValue::String(node_id) = &values["node_id"] else {
                        unreachable!("oracle node ids are strings")
                    };
                    if !nodes.contains(node_id) {
                        continue;
                    }
                    let record = format!("record:node:{node_id}");
                    let (left, right, side) = if traversal_left {
                        (identity.as_str(), record.as_str(), "left.")
                    } else {
                        (record.as_str(), identity.as_str(), "right.")
                    };
                    let traversal_values = values
                        .iter()
                        .map(|(field, value)| (format!("{side}{field}"), value.clone()))
                        .collect::<BTreeMap<_, _>>();
                    expected.insert(
                        format!("join:{}:{left}{right}", left.len()),
                        traversal_values,
                    );
                }
                let side = if traversal_left { "left." } else { "right." };
                let actual = rows(&execution)
                    .into_iter()
                    .map(|(identity, values)| {
                        let traversal_values = values
                            .into_iter()
                            .filter(|(field, _)| field.starts_with(side))
                            .collect::<BTreeMap<_, _>>();
                        (identity, traversal_values)
                    })
                    .collect::<Rows>();
                assert_eq!(actual, expected, "{text}");
                joined_rows += expected.len();
            }
        }
    }
    assert!(joined_rows > 0);
}

/// `START EACH` on a join's right side walks once from every left record and
/// equals the hand join of one single-start oracle traversal per current
/// record: the same rows, each naming the record it began at.
fn each_start_joins<E: StorageEngine>(engine: &E, seed: u64) -> Vec<QueryExecution> {
    let cursors = commit_random_graph(engine, seed);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let middle = cursors[cursors.len() / 2];
    let mut executions = Vec::new();
    let mut joined_rows = 0;
    for direction in ["OUTGOING", "INCOMING", "BOTH"] {
        for depth in [1_u16, 3] {
            for valid_at in [0_u64, 120, 260] {
                for (known, known_at) in [
                    ("HEAD".to_owned(), head.commit_cursor),
                    (middle.to_string(), middle),
                ] {
                    let text = format!(
                        "FROM record:node JOIN traverse:link START EACH node DIRECTION {direction} DEPTH {depth} ON id = start_id AT VALID {valid_at} KNOWN {known} PROJECT *"
                    );
                    let execution = run(engine, &head, &text);
                    let mut expected = Rows::new();
                    for start in active_nodes(&log, valid_at, known_at) {
                        let record = format!("record:node:{start}");
                        for (identity, values) in oracle_rows(
                            &log,
                            &kind("link"),
                            &node(&start),
                            direction,
                            depth,
                            valid_at,
                            known_at,
                        ) {
                            let mut walk = values
                                .into_iter()
                                .map(|(field, value)| (format!("right.{field}"), value))
                                .collect::<BTreeMap<_, _>>();
                            walk.insert(
                                "right.start_kind".into(),
                                RuntimeValue::String("node".into()),
                            );
                            walk.insert(
                                "right.start_id".into(),
                                RuntimeValue::String(start.clone()),
                            );
                            expected
                                .insert(format!("join:{}:{record}{identity}", record.len()), walk);
                        }
                    }
                    let actual = rows(&execution)
                        .into_iter()
                        .map(|(identity, values)| {
                            assert_eq!(values["left.id"], values["right.start_id"], "{text}");
                            let walk = values
                                .into_iter()
                                .filter(|(field, _)| field.starts_with("right."))
                                .collect::<BTreeMap<_, _>>();
                            (identity, walk)
                        })
                        .collect::<Rows>();
                    assert_eq!(actual, expected, "seed {seed}: {text}");
                    joined_rows += expected.len();
                    executions.push(execution);
                }
            }
        }
    }
    assert!(
        joined_rows > 0,
        "seed {seed} walked no edge from any record"
    );
    executions
}

#[test]
fn each_start_joins_every_record_to_its_own_walk_on_every_engine() {
    for seed in 1..=3 {
        each_start_joins(&RrflowMxStore::new(), seed);
    }
    let memory = each_start_joins(&RrflowMxStore::new(), 4);
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    let durable = each_start_joins(&kv, 4);
    assert_eq!(memory, durable);
}

/// A chain `a -> b -> c -> d` of `link` relations in an engram that also
/// holds `noise` disconnected `link` relations, `noise` `other` relations
/// leaving `a`, and `noise` unrelated nodes.
fn chain_engram<E: StorageEngine>(engine: &E, noise: usize) -> ReadStamp {
    let mut nodes = vec![RuntimeMutation::Schema { registry: schema() }];
    nodes.extend(["a", "b", "c", "d"].map(|id| record(id, None)));
    nodes.extend((0..=noise).map(|index| record(&format!("x{index}"), None)));
    commit(engine, 1, nodes);
    let edge =
        |relation_kind: &str, id: String, from: &str, to: String| RuntimeMutation::Relation {
            relation: RuntimeRelation {
                reference: RuntimeRef::new(relation_kind, id).unwrap(),
                from: node(from),
                to: node(&to),
                valid_from: 10,
                valid_to: None,
                properties: RuntimeProperties::new(),
            },
        };
    let mut relations = vec![
        edge("link", "a-b".into(), "a", "b".into()),
        edge("link", "b-c".into(), "b", "c".into()),
        edge("link", "c-d".into(), "c", "d".into()),
    ];
    for index in 0..noise {
        relations.push(edge(
            "link",
            format!("x{index}"),
            &format!("x{index}"),
            format!("x{}", index + 1),
        ));
        relations.push(edge(
            "other",
            format!("a-x{index}"),
            "a",
            format!("x{index}"),
        ));
    }
    commit(engine, 2, relations);
    engine.runtime().read_stamp(&scope()).unwrap()
}

fn path_keys(execution: &QueryExecution, path: RuntimeReadAccessPath) -> u64 {
    execution
        .read_evidence
        .paths
        .iter()
        .find(|entry| entry.path == path)
        .map_or(0, |entry| entry.keys_examined)
}

#[test]
fn traversal_evidence_follows_visited_edges_not_engram_size() {
    const NOISE: usize = 400;
    let text =
        "FROM traverse:link START node:a DIRECTION OUTGOING DEPTH 8 AT VALID 100 KNOWN HEAD PROJECT node_id, depth";
    let small = RrflowMxStore::new();
    let small_read = chain_engram(&small, 0);
    let small_run = run(&small, &small_read, text);
    let large = RrflowMxStore::new();
    let large_read = chain_engram(&large, NOISE);
    let large_run = run(&large, &large_read, text);

    assert_eq!(rows(&small_run), rows(&large_run));
    assert_eq!(large_run.returned_rows, 3);
    assert_eq!(small_run.selected_versions, large_run.selected_versions);
    for path in [
        RuntimeReadAccessPath::ReadStamp,
        RuntimeReadAccessPath::SchemaVersions,
        RuntimeReadAccessPath::RecordVersions,
        RuntimeReadAccessPath::RelationVersions,
        RuntimeReadAccessPath::AdjacencyVersions,
    ] {
        assert_eq!(
            path_keys(&small_run, path),
            path_keys(&large_run, path),
            "{path:?}"
        );
    }
    // One start identity, four frontier adjacency ranges (the last is
    // empty), and three relation identity histories.
    assert_eq!(
        path_keys(&large_run, RuntimeReadAccessPath::RecordVersions),
        1
    );
    assert_eq!(
        path_keys(&large_run, RuntimeReadAccessPath::AdjacencyVersions),
        3
    );
    assert_eq!(
        path_keys(&large_run, RuntimeReadAccessPath::RelationVersions),
        3
    );
    let adjacency_scans = large_run
        .read_evidence
        .paths
        .iter()
        .find(|entry| entry.path == RuntimeReadAccessPath::AdjacencyVersions)
        .unwrap()
        .range_scans;
    assert_eq!(adjacency_scans, 4);
    // Keep the original executor bound. A complete pipeline now additionally
    // reports its authenticated schema-capture work instead of hiding it.
    let snapshot = SnapshotStore::capture(&large).unwrap();
    let pipeline = StampedQueryPipeline::new(&snapshot, &large_read.scope, 100).unwrap();
    let bound = pipeline
        .bind(
            &parse(text).unwrap(),
            &Parameters::new(),
            &ExecutionBudget::default(),
        )
        .unwrap();
    let physical = pipeline.plan(&bound).unwrap();
    let direct = pipeline
        .execute(&physical, &ExecutionBudget::default())
        .unwrap();
    assert!(direct.read_evidence.keys_examined < 100);
    let metadata = rrflow_ql::Catalog::capture_for_sources_at(
        &large,
        large_read.clone(),
        &[],
        RuntimeReadBudget::new(100_000).unwrap(),
    )
    .unwrap();
    assert_eq!(
        large_run.read_evidence.keys_examined,
        direct.read_evidence.keys_examined + metadata.read_evidence.keys_examined
    );

    // The family ranges the reader replaced grow with the engram.
    let family = large
        .runtime()
        .read_versioned(
            &large_read,
            &[
                RuntimeVersionedSource::Relations {
                    kind: Some(kind("link")),
                },
                RuntimeVersionedSource::Records { kind: None },
            ],
            RuntimeReadBudget::new(100_000).unwrap(),
        )
        .unwrap();
    assert!(family.evidence.keys_examined > 2 * NOISE as u64);
}

#[test]
fn temporal_traversal_preserves_exact_rows_after_durable_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let engine = RrflowKvStore::open(directory.path()).unwrap();
    let cursors = commit_random_graph(&engine, 11);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let mut cases = Vec::new();
    for direction in ["OUTGOING", "INCOMING", "BOTH"] {
        for valid_at in [120, 260, 500] {
            for known_at in [cursors[cursors.len() / 2], head.commit_cursor] {
                let text = format!("FROM traverse:link START node:n0 DIRECTION {direction} DEPTH 4 AT VALID {valid_at} KNOWN {known_at} PROJECT *");
                let expected = oracle_rows(
                    &log,
                    &kind("link"),
                    &node("n0"),
                    direction,
                    4,
                    valid_at,
                    known_at,
                );
                let execution = run(&engine, &head, &text);
                assert_eq!(rows(&execution), expected, "before reopen: {text}");
                cases.push((text, expected, execution.selected_versions));
            }
        }
    }
    assert!(cases.iter().any(|(_, expected, _)| !expected.is_empty()));
    drop(engine);
    let reopened = RrflowKvStore::open(directory.path()).unwrap();
    let read = reopened.runtime().read_stamp(&scope()).unwrap();
    for (text, expected, versions) in cases {
        let execution = run(&reopened, &read, &text);
        assert_eq!(rows(&execution), expected, "after reopen: {text}");
        assert_eq!(execution.selected_versions, versions);
    }
}

/// A traversal with a target is the full traversal's row for that target:
/// breadth-first order makes its path a fewest-hops path, and the same
/// tie-break picks the same one.
fn shortest_paths<E: StorageEngine>(engine: &E, seed: u64) -> Vec<QueryExecution> {
    let cursors = commit_random_graph(engine, seed);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let middle = cursors[cursors.len() / 2];
    let mut executions = Vec::new();
    let mut found = 0;
    for start in ["n0", "n1", "n2"] {
        for target in ["n0", "n3", "n4", "n5", "absent"] {
            if start == target {
                continue;
            }
            for direction in ["OUTGOING", "BOTH"] {
                for depth in [1_u16, 4] {
                    for valid_at in [120_u64, 500] {
                        for (known, known_at) in [
                            ("HEAD".to_owned(), head.commit_cursor),
                            (middle.to_string(), middle),
                        ] {
                            let text = format!(
                                "FROM traverse:link START node:{start} TO node:{target} DIRECTION {direction} DEPTH {depth} AT VALID {valid_at} KNOWN {known} PROJECT *"
                            );
                            let execution = run(engine, &head, &text);
                            let expected = oracle_rows(
                                &log,
                                &kind("link"),
                                &node(start),
                                direction,
                                depth,
                                valid_at,
                                known_at,
                            )
                            .into_iter()
                            .filter(|(_, values)| {
                                values["node_id"] == RuntimeValue::String(target.into())
                            })
                            .collect::<Rows>();
                            assert!(expected.len() <= 1);
                            assert_eq!(rows(&execution), expected, "seed {seed}: {text}");
                            found += expected.len();
                            executions.push(execution);
                        }
                    }
                }
            }
        }
    }
    assert!(found > 0, "seed {seed} reached no target");
    executions
}

#[test]
fn shortest_path_is_the_traversal_row_of_its_target_on_every_engine() {
    for seed in 1..=3 {
        shortest_paths(&RrflowMxStore::new(), seed);
    }
    let memory = shortest_paths(&RrflowMxStore::new(), 4);
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    let durable = shortest_paths(&kv, 4);
    assert_eq!(memory, durable);
}

#[test]
fn shortest_path_reads_no_level_past_its_target() {
    let store = RrflowMxStore::new();
    let read = chain_engram(&store, 0);
    let full = run(
        &store,
        &read,
        "FROM traverse:link START node:a DIRECTION OUTGOING DEPTH 8 AT VALID 100 KNOWN HEAD PROJECT node_id, depth, path",
    );
    let shortest = run(
        &store,
        &read,
        "FROM traverse:link START node:a TO node:b DIRECTION OUTGOING DEPTH 8 AT VALID 100 KNOWN HEAD PROJECT node_id, depth, path",
    );
    let shortest_rows = rows(&shortest);
    assert_eq!(shortest_rows.len(), 1);
    let (_, values) = shortest_rows.iter().next().unwrap();
    assert_eq!(values["node_id"], RuntimeValue::String("b".into()));
    assert_eq!(values["depth"], RuntimeValue::Unsigned(1));
    // The full walk reads the adjacency of a, b, c and d; the search for b
    // stops after the first level.
    assert_eq!(path_keys(&full, RuntimeReadAccessPath::RelationVersions), 3);
    assert_eq!(
        path_keys(&shortest, RuntimeReadAccessPath::RelationVersions),
        1
    );
    assert!(
        path_keys(&shortest, RuntimeReadAccessPath::AdjacencyVersions)
            < path_keys(&full, RuntimeReadAccessPath::AdjacencyVersions)
    );
}

fn road_schema() -> RuntimeSchemaRegistry {
    let mut registry = RuntimeSchemaRegistry::empty(1, "edge filters");
    registry
        .define_record_table(
            kind("node"),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema::default(),
        )
        .unwrap();
    let property = rrflow_core::RuntimePropertySchema::required;
    registry
        .define_relation_table(
            kind("road"),
            RuntimeRelationSchema {
                from: BTreeSet::from([kind("node")]),
                to: BTreeSet::from([kind("node")]),
                properties: BTreeMap::from([
                    (
                        "weight".to_owned(),
                        property(rrflow_core::RuntimeValueType::Unsigned),
                    ),
                    (
                        "label".to_owned(),
                        property(rrflow_core::RuntimeValueType::String),
                    ),
                    (
                        "grade".to_owned(),
                        property(rrflow_core::RuntimeValueType::Integer),
                    ),
                ]),
                ..RuntimeRelationSchema::default()
            },
        )
        .unwrap();
    registry
}

fn road(
    id: &str,
    from: &str,
    to: &str,
    weight: u64,
    label: &str,
    grade: i64,
    valid: (u64, Option<u64>),
) -> RuntimeMutation {
    RuntimeMutation::Relation {
        relation: RuntimeRelation {
            reference: RuntimeRef::new("road", id).unwrap(),
            from: node(from),
            to: node(to),
            valid_from: valid.0,
            valid_to: valid.1,
            properties: RuntimeProperties::from([
                ("weight".to_owned(), RuntimeValue::Unsigned(weight)),
                ("label".to_owned(), RuntimeValue::String(label.to_owned())),
                ("grade".to_owned(), RuntimeValue::Integer(grade)),
            ]),
        },
    }
}

/// a -r1(1, toll)-> b, a -r2(9 until 200, then 1; free)-> c, b -r3-> d,
/// c -r4-> d, d -r5-> e. Grades, which are signed: r1 -2, r2 4, r3 0, r4 -7, r5 3.
fn road_engram<E: StorageEngine>(engine: &E) -> ReadStamp {
    let mut mutations = vec![RuntimeMutation::Schema {
        registry: road_schema(),
    }];
    mutations.extend(["a", "b", "c", "d", "e"].map(|id| record(id, None)));
    mutations.extend([
        road("r1", "a", "b", 1, "toll", -2, (0, None)),
        road("r2", "a", "c", 9, "free", 4, (0, Some(200))),
        road("r3", "b", "d", 2, "free", 0, (0, None)),
        road("r4", "c", "d", 3, "free", -7, (0, None)),
        road("r5", "d", "e", 1, "free", 3, (0, None)),
    ]);
    commit(engine, 1, mutations);
    commit(
        engine,
        2,
        vec![road("r2", "a", "c", 1, "free", 4, (200, None))],
    );
    engine.runtime().read_stamp(&scope()).unwrap()
}

fn reached(execution: &QueryExecution) -> BTreeMap<String, RuntimeValue> {
    rows(execution)
        .into_values()
        .map(|values| {
            let RuntimeValue::String(id) = &values["node_id"] else {
                panic!("node_id is a string");
            };
            (id.clone(), values["depth"].clone())
        })
        .collect()
}

/// An EDGE WHERE clause, the valid time it reads at, and the nodes it reaches with their depth.
type EdgeCase = (&'static str, u64, &'static [(&'static str, u64)]);

fn edge_filtered<E: StorageEngine>(engine: &E) -> Vec<BTreeMap<String, RuntimeValue>> {
    let read = road_engram(engine);
    let depth = |value: u64| RuntimeValue::Unsigned(value);
    let cases: [EdgeCase; 12] = [
        ("", 100, &[("b", 1), ("c", 1), ("d", 2), ("e", 3)]),
        (
            " EDGE WHERE weight < 5",
            100,
            &[("b", 1), ("d", 2), ("e", 3)],
        ),
        (
            " EDGE WHERE weight < 5",
            300,
            &[("b", 1), ("c", 1), ("d", 2), ("e", 3)],
        ),
        (
            " EDGE WHERE label != \"toll\"",
            100,
            &[("c", 1), ("d", 2), ("e", 3)],
        ),
        (" EDGE WHERE weight < 5 AND label = \"free\"", 100, &[]),
        (
            " EDGE WHERE weight < 5 AND label = \"free\"",
            300,
            &[("c", 1), ("d", 2), ("e", 3)],
        ),
        (" EDGE WHERE weight >= 2", 100, &[("c", 1), ("d", 2)]),
        // A whole number written in the query compares with a signed property,
        // and may be negative.
        (" EDGE WHERE grade >= 0", 100, &[("c", 1)]),
        (
            " EDGE WHERE grade > -3",
            100,
            &[("b", 1), ("c", 1), ("d", 2), ("e", 3)],
        ),
        (" EDGE WHERE grade = -7", 100, &[]),
        (" EDGE WHERE grade < 0", 100, &[("b", 1)]),
        (
            " EDGE WHERE grade != 4",
            100,
            &[("b", 1), ("d", 2), ("e", 3)],
        ),
    ];
    let mut results = Vec::new();
    for (filter, valid_at, expected) in cases {
        let text = format!(
            "FROM traverse:road START node:a DIRECTION OUTGOING DEPTH 4{filter} AT VALID {valid_at} KNOWN HEAD PROJECT node_id, depth"
        );
        let found = reached(&run(engine, &read, &text));
        let expected = expected
            .iter()
            .map(|(id, value)| ((*id).to_owned(), depth(*value)))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(found, expected, "{text}");
        results.push(found);
    }
    let shortest = run(
        engine,
        &read,
        "FROM traverse:road START node:a TO node:e DIRECTION OUTGOING DEPTH 4 EDGE WHERE label != \"toll\" AT VALID 100 KNOWN HEAD PROJECT node_id, depth, path",
    );
    let shortest = rows(&shortest);
    let (_, values) = shortest
        .iter()
        .next()
        .expect("e is reachable without tolls");
    assert_eq!(shortest.len(), 1);
    assert_eq!(
        values["path"],
        RuntimeValue::List(
            ["node:a", "node:c", "node:d", "node:e"]
                .iter()
                .map(|step| RuntimeValue::String((*step).to_owned()))
                .collect()
        )
    );
    for invalid in [
        "FROM traverse:road START node:a DIRECTION OUTGOING DEPTH 4 EDGE WHERE colour = \"red\" AT VALID 100 KNOWN HEAD PROJECT node_id",
        "FROM traverse:road START node:a DIRECTION OUTGOING DEPTH 4 EDGE WHERE weight = \"heavy\" AT VALID 100 KNOWN HEAD PROJECT node_id",
        "FROM traverse:road START node:a DIRECTION OUTGOING DEPTH 4 EDGE WHERE weight < null AT VALID 100 KNOWN HEAD PROJECT node_id",
    ] {
        let query = parse(invalid).unwrap();
        let snapshot = SnapshotStore::capture(engine).unwrap();
        let refused = StampedQueryPipeline::new(&snapshot, &read.scope, 100)
            .unwrap()
            .run(&query, &Parameters::new(), &ExecutionBudget::default());
        assert!(refused.is_err(), "{invalid}");
    }
    results
}

#[test]
fn edge_filters_decide_which_edges_a_traversal_walks_on_every_engine() {
    let memory = edge_filtered(&RrflowMxStore::new());
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    assert_eq!(memory, edge_filtered(&kv));
}
