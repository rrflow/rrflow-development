//! Graph patterns: every path that takes one edge per step, over the random
//! temporal graphs of the traversal oracle and over a typed company graph.

use super::*;

/// Every path from `start` that takes each step's edge in order and no edge
/// twice, restated over the complete log: identity to its end node and path.
fn pattern_oracle(
    log: &[RuntimeChange],
    start: &RuntimeRef,
    steps: &[(&str, &str)],
    valid_at: u64,
    known_at: u64,
) -> BTreeMap<String, (String, Vec<String>)> {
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
    let mut found = BTreeMap::new();
    if !records
        .get(start)
        .is_some_and(|record| valid(record.valid_to))
    {
        return found;
    }
    let relations = relations
        .into_values()
        .filter(|relation| valid(relation.valid_to))
        .collect::<Vec<_>>();
    let mut paths = vec![(vec![start.clone()], Vec::<RuntimeRef>::new())];
    for (relation_kind, direction) in steps {
        let mut next = Vec::new();
        for (nodes, edges) in paths {
            let current = nodes.last().unwrap();
            for relation in relations
                .iter()
                .filter(|relation| relation.reference.kind.as_str() == *relation_kind)
                .filter(|relation| !edges.contains(&relation.reference))
            {
                let reached = match *direction {
                    "OUTGOING" if &relation.from == current => &relation.to,
                    "INCOMING" if &relation.to == current => &relation.from,
                    "BOTH" if &relation.from == current => &relation.to,
                    "BOTH" if &relation.to == current => &relation.from,
                    _ => continue,
                };
                let mut nodes = nodes.clone();
                nodes.push(reached.clone());
                let mut edges = edges.clone();
                edges.push(relation.reference.clone());
                next.push((nodes, edges));
            }
        }
        paths = next;
    }
    for (nodes, edges) in paths {
        let mut identity = format!(
            "traversal:pattern:{}:{}:{}",
            steps.len(),
            start.kind,
            start.id
        );
        for edge in &edges {
            identity.push_str(&format!(":{}:{}", edge.kind, edge.id));
        }
        let end = nodes.last().unwrap().id.to_string();
        let path = nodes
            .iter()
            .map(|node| format!("{}:{}", node.kind, node.id))
            .collect();
        found.insert(identity, (end, path));
    }
    found
}

fn patterns<E: StorageEngine>(engine: &E, seed: u64) -> Vec<QueryExecution> {
    let cursors = commit_random_graph(engine, seed);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let middle = cursors[cursors.len() / 2];
    let shapes: [&[(&str, &str)]; 4] = [
        &[("link", "OUTGOING"), ("other", "INCOMING")],
        &[("link", "BOTH"), ("link", "BOTH"), ("link", "BOTH")],
        &[("other", "BOTH"), ("link", "OUTGOING")],
        &[("link", "INCOMING"), ("link", "OUTGOING")],
    ];
    let mut executions = Vec::new();
    let mut matched = 0;
    for start in ["n0", "n1", "n2", "n3", "absent"] {
        for steps in shapes {
            for valid_at in [0_u64, 120, 260] {
                for (known, known_at) in [
                    ("HEAD".to_owned(), head.commit_cursor),
                    (middle.to_string(), middle),
                ] {
                    let pattern = steps
                        .iter()
                        .map(|(relation, direction)| format!(" STEP {relation} {direction}"))
                        .collect::<String>();
                    let text = format!(
                        "FROM pattern START node:{start}{pattern} AT VALID {valid_at} KNOWN {known} PROJECT *"
                    );
                    let execution = run(engine, &head, &text);
                    let found = rows(&execution)
                        .into_iter()
                        .map(|(identity, values)| {
                            let RuntimeValue::String(end) = &values["node_id"] else {
                                panic!("node_id is a string");
                            };
                            let RuntimeValue::List(path) = &values["path"] else {
                                panic!("path is a list");
                            };
                            assert_eq!(values["depth"], RuntimeValue::Unsigned(steps.len() as u64));
                            let path = path
                                .iter()
                                .map(|step| match step {
                                    RuntimeValue::String(step) => step.clone(),
                                    other => panic!("path step {other:?}"),
                                })
                                .collect();
                            (identity, (end.clone(), path))
                        })
                        .collect::<BTreeMap<_, _>>();
                    let expected = pattern_oracle(&log, &node(start), steps, valid_at, known_at);
                    assert_eq!(found, expected, "seed {seed}: {text}");
                    matched += expected.len();
                    executions.push(execution);
                }
            }
        }
    }
    assert!(matched > 0, "seed {seed} matched no pattern");
    executions
}

#[test]
fn patterns_match_every_path_of_the_exact_graph_oracle_on_every_engine() {
    for seed in 1..=3 {
        patterns(&RrflowMxStore::new(), seed);
    }
    let memory = patterns(&RrflowMxStore::new(), 4);
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    assert_eq!(memory, patterns(&kv, 4));
}

/// A pattern from each record on a join's right side equals the hand join of
/// one oracle pattern per current record, each row naming its start.
fn each_record_patterns<E: StorageEngine>(engine: &E, seed: u64) -> Vec<QueryExecution> {
    let cursors = commit_random_graph(engine, seed);
    let head = engine.runtime().read_stamp(&scope()).unwrap();
    let log = engine
        .runtime()
        .read_changes(&head, 0, usize::MAX)
        .unwrap()
        .changes;
    let middle = cursors[cursors.len() / 2];
    let shapes: [&[(&str, &str)]; 3] = [
        &[("link", "OUTGOING"), ("other", "INCOMING")],
        &[("link", "BOTH"), ("link", "BOTH")],
        &[("other", "BOTH"), ("link", "OUTGOING")],
    ];
    let mut executions = Vec::new();
    let mut matched = 0;
    for steps in shapes {
        for valid_at in [0_u64, 120, 260] {
            for (known, known_at) in [
                ("HEAD".to_owned(), head.commit_cursor),
                (middle.to_string(), middle),
            ] {
                let pattern = steps
                    .iter()
                    .map(|(relation, direction)| format!(" STEP {relation} {direction}"))
                    .collect::<String>();
                let text = format!(
                    "FROM record:node JOIN pattern START EACH node{pattern} ON id = start_id AT VALID {valid_at} KNOWN {known} PROJECT *"
                );
                let execution = run(engine, &head, &text);
                let found = rows(&execution)
                    .into_iter()
                    .map(|(identity, values)| {
                        assert_eq!(values["left.id"], values["right.start_id"], "{text}");
                        assert_eq!(
                            values["right.start_kind"],
                            RuntimeValue::String("node".into())
                        );
                        let RuntimeValue::String(end) = &values["right.node_id"] else {
                            panic!("node_id is a string");
                        };
                        let RuntimeValue::List(path) = &values["right.path"] else {
                            panic!("path is a list");
                        };
                        let path = path
                            .iter()
                            .map(|step| match step {
                                RuntimeValue::String(step) => step.clone(),
                                other => panic!("path step {other:?}"),
                            })
                            .collect::<Vec<_>>();
                        (identity, (end.clone(), path))
                    })
                    .collect::<BTreeMap<_, _>>();
                let mut expected = BTreeMap::new();
                for start in active_nodes(&log, valid_at, known_at) {
                    let record = format!("record:node:{start}");
                    for (identity, matched) in
                        pattern_oracle(&log, &node(&start), steps, valid_at, known_at)
                    {
                        expected
                            .insert(format!("join:{}:{record}{identity}", record.len()), matched);
                    }
                }
                assert_eq!(found, expected, "seed {seed}: {text}");
                matched += expected.len();
                executions.push(execution);
            }
        }
    }
    assert!(
        matched > 0,
        "seed {seed} matched no pattern from any record"
    );
    executions
}

#[test]
fn patterns_from_each_record_join_every_record_to_its_own_paths_on_every_engine() {
    for seed in 1..=3 {
        each_record_patterns(&RrflowMxStore::new(), seed);
    }
    let memory = each_record_patterns(&RrflowMxStore::new(), 4);
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    assert_eq!(memory, each_record_patterns(&kv, 4));
}

fn work_schema() -> RuntimeSchemaRegistry {
    let mut registry = RuntimeSchemaRegistry::empty(1, "patterns");
    for table in ["person", "company", "city"] {
        registry
            .define_record_table(
                kind(table),
                RuntimeLogicalModel::Relational,
                RuntimeRecordSchema::default(),
            )
            .unwrap();
    }
    for (relation, from, to, property) in [
        ("works_at", "person", "company", Some("since")),
        ("located_in", "company", "city", None),
        ("knows", "person", "person", None),
    ] {
        registry
            .define_relation_table(
                kind(relation),
                RuntimeRelationSchema {
                    from: BTreeSet::from([kind(from)]),
                    to: BTreeSet::from([kind(to)]),
                    properties: property
                        .map(|name| {
                            BTreeMap::from([(
                                name.to_owned(),
                                rrflow_core::RuntimePropertySchema::required(
                                    rrflow_core::RuntimeValueType::Unsigned,
                                ),
                            )])
                        })
                        .unwrap_or_default(),
                    ..RuntimeRelationSchema::default()
                },
            )
            .unwrap();
    }
    registry
}

fn edge(
    relation: (&str, &str),
    from: (&str, &str),
    to: (&str, &str),
    since: Option<u64>,
    valid_to: Option<u64>,
) -> RuntimeMutation {
    RuntimeMutation::Relation {
        relation: RuntimeRelation {
            reference: RuntimeRef::new(relation.0, relation.1).unwrap(),
            from: RuntimeRef::new(from.0, from.1).unwrap(),
            to: RuntimeRef::new(to.0, to.1).unwrap(),
            valid_from: 0,
            valid_to,
            properties: since
                .map(|since| {
                    RuntimeProperties::from([("since".to_owned(), RuntimeValue::Unsigned(since))])
                })
                .unwrap_or_default(),
        },
    }
}

/// ann and bob work at acme, ann also at beta; acme is in oslo and, until
/// valid time 150, in rome; beta is in rome; ann and bob know each other.
fn work_engram<E: StorageEngine>(engine: &E) -> ReadStamp {
    let mut mutations = vec![RuntimeMutation::Schema {
        registry: work_schema(),
    }];
    for (table, id) in [
        ("person", "ann"),
        ("person", "bob"),
        ("company", "acme"),
        ("company", "beta"),
        ("city", "oslo"),
        ("city", "rome"),
    ] {
        mutations.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new(table, id).unwrap(),
                valid_from: 0,
                valid_to: None,
                properties: RuntimeProperties::new(),
            },
        });
    }
    mutations.extend([
        edge(
            ("works_at", "w1"),
            ("person", "ann"),
            ("company", "acme"),
            Some(2018),
            None,
        ),
        edge(
            ("works_at", "w2"),
            ("person", "ann"),
            ("company", "beta"),
            Some(2022),
            None,
        ),
        edge(
            ("works_at", "w3"),
            ("person", "bob"),
            ("company", "acme"),
            Some(2020),
            None,
        ),
        edge(
            ("located_in", "l1"),
            ("company", "acme"),
            ("city", "oslo"),
            None,
            None,
        ),
        edge(
            ("located_in", "l2"),
            ("company", "beta"),
            ("city", "rome"),
            None,
            None,
        ),
        edge(
            ("located_in", "l3"),
            ("company", "acme"),
            ("city", "rome"),
            None,
            Some(150),
        ),
        edge(
            ("knows", "k1"),
            ("person", "ann"),
            ("person", "bob"),
            None,
            None,
        ),
        edge(
            ("knows", "k2"),
            ("person", "bob"),
            ("person", "ann"),
            None,
            None,
        ),
    ]);
    commit(engine, 1, mutations);
    engine.runtime().read_stamp(&scope()).unwrap()
}

/// Each match as its relations, in row order.
fn matches(execution: &QueryExecution) -> Vec<Vec<String>> {
    execution
        .batches
        .iter()
        .flat_map(|batch| &batch.rows)
        .map(|row| {
            let RuntimeValue::List(relations) = &row.values["relations"] else {
                panic!("relations is a list");
            };
            relations
                .iter()
                .map(|relation| match relation {
                    RuntimeValue::String(relation) => relation.clone(),
                    other => panic!("relation {other:?}"),
                })
                .collect()
        })
        .collect()
}

fn typed_patterns<E: StorageEngine>(engine: &E) -> Vec<Vec<Vec<String>>> {
    let read = work_engram(engine);
    let cases: [(&str, u64, &[&[&str]]); 6] = [
        (
            "STEP works_at OUTGOING STEP located_in OUTGOING",
            100,
            &[
                &["works_at:w1", "located_in:l1"],
                &["works_at:w1", "located_in:l3"],
                &["works_at:w2", "located_in:l2"],
            ],
        ),
        (
            "STEP works_at OUTGOING STEP located_in OUTGOING",
            200,
            &[
                &["works_at:w1", "located_in:l1"],
                &["works_at:w2", "located_in:l2"],
            ],
        ),
        (
            "STEP works_at OUTGOING EDGE WHERE since < 2020 STEP located_in OUTGOING",
            100,
            &[
                &["works_at:w1", "located_in:l1"],
                &["works_at:w1", "located_in:l3"],
            ],
        ),
        // Colleagues: the second step may not walk back over the first edge.
        (
            "STEP works_at OUTGOING STEP works_at INCOMING",
            100,
            &[&["works_at:w1", "works_at:w3"]],
        ),
        // A node may be reached again over a different edge.
        (
            "STEP knows OUTGOING STEP knows OUTGOING",
            100,
            &[&["knows:k1", "knows:k2"]],
        ),
        (
            "STEP knows BOTH STEP works_at OUTGOING STEP located_in OUTGOING",
            100,
            &[
                &["knows:k1", "works_at:w3", "located_in:l1"],
                &["knows:k1", "works_at:w3", "located_in:l3"],
                &["knows:k2", "works_at:w3", "located_in:l1"],
                &["knows:k2", "works_at:w3", "located_in:l3"],
            ],
        ),
    ];
    let mut results = Vec::new();
    for (steps, valid_at, expected) in cases {
        let text = format!(
            "FROM pattern START person:ann {steps} AT VALID {valid_at} KNOWN HEAD PROJECT node_id, path, relations"
        );
        let found = matches(&run(engine, &read, &text));
        let mut sorted = found.clone();
        sorted.sort();
        assert_eq!(found, sorted, "rows come in relation order: {text}");
        let expected = expected
            .iter()
            .map(|relations| {
                relations
                    .iter()
                    .map(|relation| (*relation).to_owned())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(found, expected, "{text}");
        results.push(found);
    }
    let snapshot = SnapshotStore::capture(engine).unwrap();
    let pipeline = StampedQueryPipeline::new(&snapshot, &read.scope, 100).unwrap();
    for (invalid, reason) in [
        ("STEP located_in OUTGOING", "cannot follow"),
        (
            "STEP works_at OUTGOING STEP knows OUTGOING",
            "cannot follow",
        ),
        ("STEP works_at INCOMING", "cannot follow"),
        ("STEP employs OUTGOING", "not registered"),
        (
            "STEP works_at OUTGOING EDGE WHERE rank = 1",
            "not a declared property",
        ),
        (
            "STEP works_at OUTGOING EDGE WHERE since = \"2020\"",
            "since",
        ),
    ] {
        let text = format!(
            "FROM pattern START person:ann {invalid} AT VALID 100 KNOWN HEAD PROJECT node_id"
        );
        let error = pipeline
            .run(
                &parse(&text).unwrap(),
                &Parameters::new(),
                &ExecutionBudget::default(),
            )
            .expect_err(&text)
            .to_string();
        assert!(error.contains(reason), "{text}: {error}");
    }
    let tight = ExecutionBudget {
        max_input_rows: 2,
        ..ExecutionBudget::default()
    };
    let error = pipeline
        .run(
            &parse("FROM pattern START person:ann STEP works_at OUTGOING STEP located_in OUTGOING AT VALID 100 KNOWN HEAD PROJECT node_id").unwrap(),
            &Parameters::new(),
            &tight,
        )
        .expect_err("three paths exceed a two-row budget")
        .to_string();
    assert!(error.contains("input budget"), "{error}");
    results
}

#[test]
fn patterns_chain_steps_over_different_relations_on_every_engine() {
    let memory = typed_patterns(&RrflowMxStore::new());
    let directory = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(directory.path()).unwrap();
    assert_eq!(memory, typed_patterns(&kv));
}
