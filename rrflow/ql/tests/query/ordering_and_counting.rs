//! ORDER BY, OFFSET, COUNT and OR / NOT / IN, each checked against a plain
//! Rust reference over the same committed records.

use super::*;

/// One task: its id and the properties a reference evaluates.
struct Task {
    id: &'static str,
    priority: Option<u64>,
    owner: Option<&'static str>,
    done: bool,
    title: &'static str,
}

const TASKS: &[Task] = &[
    Task {
        id: "t01",
        priority: Some(3),
        owner: Some("ana"),
        done: false,
        title: "frontier runtime plan",
    },
    Task {
        id: "t02",
        priority: None,
        owner: Some("bo"),
        done: true,
        title: "storage notes",
    },
    Task {
        id: "t03",
        priority: Some(1),
        owner: None,
        done: false,
        title: "runtime budget",
    },
    Task {
        id: "t04",
        priority: Some(3),
        owner: Some("bo"),
        done: true,
        title: "frontier index",
    },
    Task {
        id: "t05",
        priority: Some(7),
        owner: Some("cy"),
        done: false,
        title: "query planner",
    },
    Task {
        id: "t06",
        priority: None,
        owner: None,
        done: false,
        title: "frontier",
    },
    Task {
        id: "t07",
        priority: Some(1),
        owner: Some("ana"),
        done: true,
        title: "release checklist",
    },
    Task {
        id: "t08",
        priority: Some(5),
        owner: Some("cy"),
        done: false,
        title: "runtime frontier review",
    },
    Task {
        id: "t09",
        priority: Some(3),
        owner: None,
        done: false,
        title: "notes",
    },
    Task {
        id: "t10",
        priority: Some(9),
        owner: Some("ana"),
        done: true,
        title: "plan",
    },
    Task {
        id: "t11",
        priority: None,
        owner: Some("cy"),
        done: false,
        title: "frontier frontier",
    },
    Task {
        id: "t12",
        priority: Some(5),
        owner: Some("bo"),
        done: false,
        title: "budget runtime",
    },
];

fn task_schema() -> RuntimeMutation {
    let mut registry = RuntimeSchemaRegistry::empty(1, "ordering fixture");
    registry
        .define_record_table(
            RuntimeType::new("task").unwrap(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: BTreeMap::from([
                    (
                        "priority".into(),
                        RuntimePropertySchema::optional(RuntimeValueType::Unsigned),
                    ),
                    (
                        "owner".into(),
                        RuntimePropertySchema::optional(RuntimeValueType::String),
                    ),
                    (
                        "done".into(),
                        RuntimePropertySchema::required(RuntimeValueType::Bool),
                    ),
                    (
                        "title".into(),
                        RuntimePropertySchema::required(RuntimeValueType::String),
                    ),
                    (
                        "cost".into(),
                        RuntimePropertySchema::optional(RuntimeValueType::Decimal),
                    ),
                ]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    RuntimeMutation::Schema { registry }
}

fn task_commit() -> RuntimeCommit {
    let mut mutations = vec![task_schema()];
    for task in TASKS {
        let mut properties = RuntimeProperties::new();
        properties.insert("done".into(), RuntimeValue::Bool(task.done));
        properties.insert("title".into(), value(task.title));
        properties.insert("cost".into(), RuntimeValue::Decimal("1.5".into()));
        if let Some(priority) = task.priority {
            properties.insert("priority".into(), RuntimeValue::Unsigned(priority));
        }
        if let Some(owner) = task.owner {
            properties.insert("owner".into(), value(owner));
        }
        mutations.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new("task", task.id).unwrap(),
                valid_from: 10,
                valid_to: None,
                properties,
            },
        });
    }
    RuntimeCommit {
        scope: ScopeId::new("instance:test").unwrap(),
        at: 100,
        actor: "agent:test".into(),
        expected_cursor: 0,
        mutations,
    }
}

fn task_store() -> RrflowMxStore {
    let store = RrflowMxStore::new();
    store.runtime().commit(&task_commit()).unwrap();
    store
}

fn task_catalog<E: StorageEngine>(engine: &E) -> Catalog {
    Catalog::capture_for_sources(
        engine,
        &ScopeId::new("instance:test").unwrap(),
        &[Source::Record {
            kind: RuntimeType::new("task").unwrap(),
        }],
        read_budget(),
    )
    .unwrap()
}

fn run<E: StorageEngine>(engine: &E, clauses: &str) -> Vec<rrflow_ql::QueryRow> {
    let text = format!("FROM record:task AT VALID 100 KNOWN HEAD {clauses}");
    let query = parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
    let bound = bind(&query, &Parameters::new(), &task_catalog(engine))
        .unwrap_or_else(|error| panic!("{text}: {error}"));
    flattened_rows(&execute(engine, &plan(&bound).unwrap(), &ExecutionBudget::default()).unwrap())
}

fn ids(rows: &[rrflow_ql::QueryRow]) -> Vec<String> {
    rows.iter()
        .map(|row| match &row.values["id"] {
            RuntimeValue::String(id) => id.clone(),
            other => panic!("id is not a string: {other:?}"),
        })
        .collect()
}

/// The reference order: PostgreSQL places nulls after every value ascending
/// and before every value descending; ties fall back to the identity.
fn reference_order(key: impl Fn(&Task) -> Option<u64>, descending: bool) -> Vec<String> {
    let mut tasks = TASKS.iter().collect::<Vec<_>>();
    tasks.sort_by(|left, right| {
        let order = match (key(left), key(right)) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            (Some(left), Some(right)) => left.cmp(&right),
        };
        let order = if descending { order.reverse() } else { order };
        order.then_with(|| left.id.cmp(right.id))
    });
    tasks.into_iter().map(|task| task.id.to_owned()).collect()
}

#[test]
fn order_by_sorts_by_its_keys_with_postgres_null_placement_then_by_identity() {
    let store = task_store();
    assert_eq!(
        ids(&run(&store, "PROJECT id ORDER BY priority")),
        reference_order(|task| task.priority, false)
    );
    assert_eq!(
        ids(&run(&store, "PROJECT id ORDER BY priority DESC")),
        reference_order(|task| task.priority, true)
    );
    // NULLS LAST on a descending key moves the nulls behind every value.
    let mut descending_nulls_last = reference_order(|task| task.priority, true);
    descending_nulls_last.rotate_left(3);
    assert_eq!(
        ids(&run(&store, "PROJECT id ORDER BY priority DESC NULLS LAST")),
        descending_nulls_last
    );
    // Two keys: owner ascending with its nulls first, then priority descending.
    let mut expected = TASKS.iter().collect::<Vec<_>>();
    expected.sort_by(|left, right| {
        let owner = match (left.owner, right.owner) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(left), Some(right)) => left.cmp(right),
        };
        let priority = match (left.priority, right.priority) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(left), Some(right)) => right.cmp(&left),
        };
        owner.then(priority).then_with(|| left.id.cmp(right.id))
    });
    assert_eq!(
        ids(&run(
            &store,
            "PROJECT id ORDER BY owner ASC NULLS FIRST, priority DESC"
        )),
        expected
            .iter()
            .map(|task| task.id.to_owned())
            .collect::<Vec<_>>()
    );
}

#[test]
fn offset_and_limit_page_every_row_exactly_once_in_order() {
    let store = task_store();
    let whole = ids(&run(&store, "PROJECT id ORDER BY priority DESC"));
    for size in [1usize, 5, 7, 12, 20] {
        let mut paged = Vec::new();
        let mut offset = 0;
        loop {
            let page = ids(&run(
                &store,
                &format!("PROJECT id ORDER BY priority DESC LIMIT {size} OFFSET {offset}"),
            ));
            assert!(page.len() <= size);
            if page.is_empty() {
                break;
            }
            offset += page.len();
            paged.extend(page);
        }
        assert_eq!(paged, whole, "page size {size}");
    }
    // OFFSET alone skips; past the end it is empty, not an error.
    assert_eq!(ids(&run(&store, "PROJECT id OFFSET 10")), ["t11", "t12"]);
    assert!(run(&store, "PROJECT id OFFSET 12").is_empty());
}

/// Each condition and the two-valued reference it must equal: a null field
/// is unequal to every value, and NOT inverts exactly.
type Reference = fn(&Task) -> bool;

fn conditions() -> Vec<(&'static str, Reference)> {
    vec![
        ("priority > 4 OR done = true", |task| {
            task.priority.is_some_and(|p| p > 4) || task.done
        }),
        ("NOT done = true", |task| !task.done),
        ("NOT priority = 3", |task| task.priority != Some(3)),
        ("priority != 3", |task| task.priority != Some(3)),
        ("owner IN (\"ana\", \"cy\")", |task| {
            matches!(task.owner, Some("ana" | "cy"))
        }),
        ("owner NOT IN (\"ana\", \"cy\")", |task| {
            !matches!(task.owner, Some("ana" | "cy"))
        }),
        ("owner IN (\"bo\", null)", |task| {
            matches!(task.owner, Some("bo") | None)
        }),
        ("NOT (owner = \"ana\" OR priority < 3)", |task| {
            !(task.owner == Some("ana") || task.priority.is_some_and(|p| p < 3))
        }),
        (
            "done = false AND (owner = \"cy\" OR owner = null) AND NOT priority IN (5)",
            |task| {
                !task.done && matches!(task.owner, Some("cy") | None) && task.priority != Some(5)
            },
        ),
        (
            "priority >= 3 AND priority <= 5 OR owner = \"bo\" AND NOT done = false",
            |task| {
                task.priority.is_some_and(|p| (3..=5).contains(&p))
                    || (task.owner == Some("bo") && task.done)
            },
        ),
    ]
}

#[test]
fn or_not_and_in_match_a_two_valued_reference() {
    let store = task_store();
    for (condition, reference) in conditions() {
        let expected = TASKS
            .iter()
            .filter(|task| reference(task))
            .map(|task| task.id.to_owned())
            .collect::<Vec<_>>();
        assert_eq!(
            ids(&run(&store, &format!("WHERE {condition} PROJECT id"))),
            expected,
            "{condition}"
        );
    }
}

#[test]
fn count_returns_one_row_with_the_number_of_rows_every_predicate_admits() {
    let store = task_store();
    let count = |clauses: &str| {
        let rows = run(&store, clauses);
        assert_eq!(rows.len(), 1, "{clauses}");
        assert_eq!(rows[0].identity, "aggregate:count");
        assert_eq!(rows[0].values.len(), 1);
        match rows[0].values["count"] {
            RuntimeValue::Unsigned(count) => count,
            ref other => panic!("count is not unsigned: {other:?}"),
        }
    };
    assert_eq!(count("PROJECT COUNT(*)"), TASKS.len() as u64);
    assert_eq!(
        count("WHERE done = true PROJECT COUNT(*)"),
        TASKS.iter().filter(|task| task.done).count() as u64
    );
    for (condition, reference) in conditions() {
        assert_eq!(
            count(&format!("WHERE {condition} PROJECT COUNT(*)")),
            TASKS.iter().filter(|task| reference(task)).count() as u64,
            "{condition}"
        );
    }
    let text = "SELECT COUNT(*) FROM record:task AT VALID 100 KNOWN HEAD WHERE owner = \"zed\"";
    let bound = bind(
        &parse(text).unwrap(),
        &Parameters::new(),
        &task_catalog(&store),
    )
    .unwrap();
    let rows = flattened_rows(
        &execute(&store, &plan(&bound).unwrap(), &ExecutionBudget::default()).unwrap(),
    );
    assert_eq!(rows[0].values["count"], RuntimeValue::Unsigned(0));
}

#[test]
fn match_ranking_pages_with_offset_and_counts_its_matches() {
    let store = task_store();
    let ranked = ids(&run(&store, "WHERE title MATCH \"frontier\" PROJECT id"));
    assert!(ranked.len() >= 4, "{ranked:?}");
    assert_eq!(
        ids(&run(
            &store,
            "WHERE title MATCH \"frontier\" PROJECT id LIMIT 2 OFFSET 1"
        )),
        ranked[1..3]
    );
    let rows = run(&store, "WHERE title MATCH \"frontier\" PROJECT COUNT(*)");
    assert_eq!(
        rows[0].values["count"],
        RuntimeValue::Unsigned(ranked.len() as u64)
    );
}

#[test]
fn the_plan_names_its_order_and_both_persistent_engines_agree() {
    let memory = task_store();
    let kv_root = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(kv_root.path()).unwrap();
    kv.runtime().commit(&task_commit()).unwrap();
    let clauses = "WHERE NOT done = true OR owner IN (\"bo\") PROJECT id, priority ORDER BY priority DESC LIMIT 4 OFFSET 2";
    assert_eq!(run(&memory, clauses), run(&kv, clauses));
    let text = format!("FROM record:task AT VALID 100 KNOWN HEAD {clauses}");
    let bound = bind(
        &parse(&text).unwrap(),
        &Parameters::new(),
        &task_catalog(&memory),
    )
    .unwrap();
    let physical = plan(&bound).unwrap();
    assert_eq!(
        physical.explanation.contract.deterministic_order,
        "priority DESC NULLS FIRST, identity_ascending"
    );
}

#[test]
fn order_by_refuses_a_field_whose_order_would_be_wrong_or_unknown() {
    let store = task_store();
    let catalog = task_catalog(&store);
    for clauses in ["PROJECT id ORDER BY cost", "PROJECT id ORDER BY missing"] {
        let text = format!("FROM record:task AT VALID 100 KNOWN HEAD {clauses}");
        assert!(
            matches!(
                bind(&parse(&text).unwrap(), &Parameters::new(), &catalog),
                Err(Error::Binding(_))
            ),
            "{clauses}"
        );
    }
    let text = "FROM record:task AT VALID 100 KNOWN HEAD WHERE owner IN (\"ana\", 3) PROJECT id";
    assert!(matches!(
        bind(&parse(text).unwrap(), &Parameters::new(), &catalog),
        Err(Error::Binding(_))
    ));
}
