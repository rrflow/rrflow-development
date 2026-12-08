//! NEAREST ranks the vectors WHERE admits by an exact distance, checked
//! against a plain Rust reference over the same committed vectors, on the
//! in-memory and the persistent engine.

use super::*;
use rrflow_core::{RuntimeVector, VectorCollectionAddress, VectorValue};

const DIMENSIONS: usize = 6;
const CHUNKS: usize = 40;

/// A deterministic spread of components in [-1, 1).
fn components(seed: usize) -> Vec<f32> {
    let mut state = (seed as u64).wrapping_mul(6_364_136_223_846_793_005) ^ 0x9e37_79b9;
    (0..DIMENSIONS)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        })
        .collect()
}

fn chunk_id(index: usize) -> String {
    format!("c{index:02}")
}

fn lang(index: usize) -> &'static str {
    if index.is_multiple_of(3) {
        "fr"
    } else {
        "en"
    }
}

fn vector(id: &str, value: VectorValue, lang: &str, valid_from: u64) -> RuntimeMutation {
    RuntimeMutation::Vector {
        vector: RuntimeVector {
            reference: RuntimeRef::new("chunk", id).unwrap(),
            subject: RuntimeRef::new("note", id).unwrap(),
            collection: VectorCollectionAddress {
                collection_id: "notes".into(),
                vector_name: "body".into(),
            },
            field: "body".into(),
            valid_from,
            valid_to: None,
            value,
            provenance: None,
            properties: RuntimeProperties::from([("lang".into(), value_of(lang))]),
        },
    }
}

fn value_of(text: &str) -> RuntimeValue {
    RuntimeValue::String(text.into())
}

/// The vector each chunk holds at valid time 100, as the commits leave it.
fn current() -> BTreeMap<String, (Vec<f32>, &'static str)> {
    let mut current = (0..CHUNKS)
        .map(|index| (chunk_id(index), (components(index), lang(index))))
        .collect::<BTreeMap<_, _>>();
    // c05 is replaced by a later version; c07 is retired; c09's next version
    // only starts after the read.
    current.insert(chunk_id(5), (components(500), lang(5)));
    current.remove(&chunk_id(7));
    current
}

fn commits() -> Vec<RuntimeCommit> {
    let mut registry = RuntimeSchemaRegistry::empty(1, "nearest fixture");
    registry.tables.insert(
        RuntimeType::new("note").unwrap(),
        RuntimeTableSchema::schemaless(RuntimeLogicalModel::Document),
    );
    let mut chunk = RuntimeTableSchema::strict(RuntimeLogicalModel::Vector);
    chunk.properties.insert(
        "lang".into(),
        RuntimePropertySchema::required(RuntimeValueType::String),
    );
    registry
        .tables
        .insert(RuntimeType::new("chunk").unwrap(), chunk);
    let mut first = vec![RuntimeMutation::Schema { registry }];
    for index in 0..CHUNKS {
        first.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new("note", chunk_id(index)).unwrap(),
                valid_from: 10,
                valid_to: None,
                properties: RuntimeProperties::new(),
            },
        });
        first.push(vector(
            &chunk_id(index),
            VectorValue::Dense {
                values: components(index),
            },
            lang(index),
            10,
        ));
    }
    let second = vec![
        vector(
            &chunk_id(5),
            VectorValue::Dense {
                values: components(500),
            },
            lang(5),
            50,
        ),
        RuntimeMutation::Retire {
            retirement: RuntimeRetirement {
                model: RuntimeLogicalModel::Vector,
                reference: RuntimeRef::new("chunk", chunk_id(7)).unwrap(),
                effective_at: 60,
            },
        },
        vector(
            &chunk_id(9),
            VectorValue::Dense {
                values: components(900),
            },
            lang(9),
            200,
        ),
    ];
    [first, second]
        .into_iter()
        .enumerate()
        .map(|(index, mutations)| RuntimeCommit {
            scope: ScopeId::new("instance:test").unwrap(),
            at: 100 + index as u64,
            actor: "agent:test".into(),
            expected_cursor: 0,
            mutations,
        })
        .collect()
}

fn commit_all<E: StorageEngine>(engine: &E) {
    for mut commit in commits() {
        commit.expected_cursor = engine.runtime().cursor().unwrap();
        engine.runtime().commit(&commit).unwrap();
    }
}

fn engines() -> (RrflowMxStore, RrflowKvStore, tempfile::TempDir) {
    let memory = RrflowMxStore::new();
    commit_all(&memory);
    let root = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(root.path()).unwrap();
    commit_all(&kv);
    (memory, kv, root)
}

fn catalog<E: StorageEngine>(engine: &E) -> Catalog {
    Catalog::capture_for_sources(
        engine,
        &ScopeId::new("instance:test").unwrap(),
        &[Source::Vector {
            kind: RuntimeType::new("chunk").unwrap(),
        }],
        read_budget(),
    )
    .unwrap()
}

fn query_vector(values: &[&str]) -> Parameters {
    Parameters::from([(
        "q".into(),
        RuntimeValue::List(
            values
                .iter()
                .map(|value| RuntimeValue::Decimal((*value).into()))
                .collect(),
        ),
    )])
}

fn try_run<E: StorageEngine>(
    engine: &E,
    clauses: &str,
    parameters: &Parameters,
) -> Result<Vec<rrflow_ql::QueryRow>, Error> {
    let text = format!("FROM vector:chunk AT VALID 100 KNOWN HEAD {clauses}");
    let query = parse(&text).map_err(|error| Error::Binding(error.to_string()))?;
    let bound = bind(&query, parameters, &catalog(engine))?;
    Ok(flattened_rows(&execute(
        engine,
        &plan(&bound)?,
        &ExecutionBudget::default(),
    )?))
}

fn run<E: StorageEngine>(
    engine: &E,
    clauses: &str,
    parameters: &Parameters,
) -> Vec<rrflow_ql::QueryRow> {
    try_run(engine, clauses, parameters).unwrap_or_else(|error| panic!("{clauses}: {error}"))
}

/// The reference distance, written out per metric over dense values.
fn reference_distance(metric: &str, query: &[f64], stored: &[f32]) -> f64 {
    let stored = stored
        .iter()
        .map(|value| f64::from(*value))
        .collect::<Vec<_>>();
    let dot = query.iter().zip(&stored).map(|(a, b)| a * b).sum::<f64>();
    match metric {
        "COSINE" => {
            let query_norm = query.iter().map(|a| a * a).sum::<f64>().sqrt();
            let stored_norm = stored.iter().map(|b| b * b).sum::<f64>().sqrt();
            1.0 - dot / (query_norm * stored_norm)
        }
        "DOT" => -dot,
        "EUCLIDEAN" => query
            .iter()
            .zip(&stored)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            .sqrt(),
        "MANHATTAN" => query.iter().zip(&stored).map(|(a, b)| (a - b).abs()).sum(),
        other => panic!("no reference for {other}"),
    }
}

/// Identities and distances, nearest first, of the admitted chunks.
fn reference(
    metric: &str,
    query: &[f64],
    admit: impl Fn(&str) -> bool,
    offset: usize,
    limit: usize,
) -> Vec<(String, String, u64)> {
    let mut ranked = current()
        .into_iter()
        .filter(|(_, (_, lang))| admit(lang))
        .map(|(id, (values, _))| (id, reference_distance(metric, query, &values)))
        .collect::<Vec<_>>();
    ranked.sort_by(|left, right| left.1.total_cmp(&right.1).then(left.0.cmp(&right.0)));
    ranked
        .into_iter()
        .enumerate()
        .skip(offset)
        .take(limit)
        .map(|(position, (id, distance))| {
            (
                format!("vector:chunk:{id}"),
                format!("{distance:.17}"),
                position as u64 + 1,
            )
        })
        .collect()
}

fn ranked(rows: &[rrflow_ql::QueryRow]) -> Vec<(String, String, u64)> {
    rows.iter()
        .map(|row| {
            let Some(RuntimeValue::Decimal(distance)) = row.values.get("_distance") else {
                panic!("row {} has no distance", row.identity);
            };
            let Some(RuntimeValue::Unsigned(rank)) = row.values.get("_rank") else {
                panic!("row {} has no rank", row.identity);
            };
            (row.identity.clone(), distance.clone(), *rank)
        })
        .collect()
}

const QUERY: &[&str] = &["0.25", "-0.5", "0.125", "0.75", "-1", "0.3"];

fn query_values() -> Vec<f64> {
    QUERY
        .iter()
        .map(|value| f64::from(value.parse::<f32>().unwrap()))
        .collect()
}

#[test]
fn nearest_ranks_exact_distances_on_every_engine() {
    let (memory, kv, _root) = engines();
    let parameters = query_vector(QUERY);
    for metric in ["COSINE", "DOT", "EUCLIDEAN", "MANHATTAN"] {
        for (clauses, admit, offset, limit) in [
            (
                format!("NEAREST TO $q METRIC {metric} LIMIT 7"),
                (|_: &str| true) as fn(&str) -> bool,
                0,
                7,
            ),
            (
                format!("WHERE lang = \"en\" NEAREST TO $q METRIC {metric} LIMIT 4 OFFSET 2"),
                |lang: &str| lang == "en",
                2,
                4,
            ),
            // More neighbours asked for than admitted: every admitted row.
            (
                format!("WHERE lang = \"fr\" NEAREST TO $q METRIC {metric} LIMIT 100"),
                |lang: &str| lang == "fr",
                0,
                100,
            ),
        ] {
            let expected = reference(metric, &query_values(), admit, offset, limit);
            assert!(!expected.is_empty(), "{clauses}");
            assert_eq!(
                ranked(&run(&memory, &clauses, &parameters)),
                expected,
                "{clauses}"
            );
            assert_eq!(
                ranked(&run(&kv, &clauses, &parameters)),
                expected,
                "{clauses}"
            );
        }
    }
    // COSINE is the default metric, and the rows keep their vector columns.
    let rows = run(&memory, "NEAREST TO $q LIMIT 3", &parameters);
    assert_eq!(
        ranked(&rows),
        reference("COSINE", &query_values(), |_| true, 0, 3)
    );
    let first = &rows[0].values;
    assert_eq!(first.get("collection_id"), Some(&value_of("notes")));
    assert_eq!(first.get("dimensions"), Some(&RuntimeValue::Unsigned(6)));
    assert!(first.contains_key("lang") && first.contains_key("subject_id"));
    // The retired chunk and the future version never rank.
    let everything = ranked(&run(&kv, "NEAREST TO $q LIMIT 100", &parameters));
    assert_eq!(everything.len(), CHUNKS - 1);
    assert!(everything.iter().all(|(id, ..)| id != "vector:chunk:c07"));
}

#[test]
fn nearest_measures_from_a_stored_vector_and_projects_its_outputs() {
    let (memory, kv, _root) = engines();
    let anchor = current()[&chunk_id(4)].0.clone();
    let anchor = anchor
        .iter()
        .map(|value| f64::from(*value))
        .collect::<Vec<_>>();
    let expected = reference("EUCLIDEAN", &anchor, |_| true, 0, 5);
    assert_eq!(expected[0].0, "vector:chunk:c04");
    measures_from_a_stored_vector(&memory, &expected);
    measures_from_a_stored_vector(&kv, &expected);
}

fn measures_from_a_stored_vector<E: StorageEngine>(engine: &E, expected: &[(String, String, u64)]) {
    let rows = run(
        engine,
        "NEAREST TO chunk:c04 METRIC EUCLIDEAN LIMIT 5",
        &Parameters::new(),
    );
    assert_eq!(ranked(&rows), expected);
    let projected = run(
        engine,
        "NEAREST TO chunk:c04 METRIC EUCLIDEAN PROJECT subject_id, _rank LIMIT 2",
        &Parameters::new(),
    );
    assert_eq!(
        projected[0].values,
        RuntimeProperties::from([
            ("subject_id".into(), value_of("c04")),
            ("_rank".into(), RuntimeValue::Unsigned(1)),
        ])
    );
}

#[test]
fn nearest_measures_a_sparse_vector_as_its_dense_form() {
    let memory = RrflowMxStore::new();
    commit_all(&memory);
    let mut commit = RuntimeCommit {
        scope: ScopeId::new("instance:test").unwrap(),
        at: 103,
        actor: "agent:test".into(),
        expected_cursor: memory.runtime().cursor().unwrap(),
        mutations: vec![vector(
            "s1",
            VectorValue::Sparse {
                dimensions: DIMENSIONS as u32,
                indices: vec![1, 4],
                values: vec![-0.5, -1.0],
            },
            "en",
            10,
        )],
    };
    commit.mutations.insert(
        0,
        RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new("note", "s1").unwrap(),
                valid_from: 10,
                valid_to: None,
                properties: RuntimeProperties::new(),
            },
        },
    );
    memory.runtime().commit(&commit).unwrap();
    // The query, cut to the sparse vector's two components, is nearest to it.
    let parameters = query_vector(&["0", "-0.5", "0", "0", "-1", "0"]);
    let rows = run(
        &memory,
        "NEAREST TO $q METRIC MANHATTAN LIMIT 1",
        &parameters,
    );
    assert_eq!(rows[0].identity, "vector:chunk:s1");
    assert_eq!(
        rows[0].values.get("_distance"),
        Some(&RuntimeValue::Decimal(format!("{:.17}", 0.0)))
    );
}

#[test]
fn nearest_refuses_what_it_cannot_measure_exactly() {
    let (memory, _kv, _root) = engines();
    let parameters = query_vector(QUERY);
    for clauses in [
        // The ranking owns order and needs a number of neighbours.
        "NEAREST TO $q",
        "NEAREST TO $q ORDER BY id LIMIT 3",
        "NEAREST TO $q PROJECT COUNT(*) LIMIT 3",
        "NEAREST TO $q METRIC HAMMING LIMIT 3",
        "NEAREST TO $q NEAREST TO $q LIMIT 3",
        "NEAREST TO other:c01 LIMIT 3",
        "WHERE lang MATCH \"en\" NEAREST TO $q LIMIT 3",
        "NEAREST TO $q PROJECT _secret LIMIT 3",
    ] {
        assert!(
            try_run(&memory, clauses, &parameters).is_err(),
            "{clauses} was accepted"
        );
    }
    let refused = |clauses: &str, parameters: &Parameters| {
        try_run(&memory, clauses, parameters)
            .expect_err(clauses)
            .to_string()
    };
    assert!(refused("NEAREST TO $missing LIMIT 3", &parameters).contains("list of numbers"));
    assert!(refused(
        "NEAREST TO $q LIMIT 3",
        &Parameters::from([("q".into(), value_of("not a vector"))])
    )
    .contains("list of numbers"));
    assert!(refused("NEAREST TO $q LIMIT 3", &query_vector(&["1", "2"])).contains("dimensions"));
    assert!(
        refused("NEAREST TO $q LIMIT 3", &query_vector(&["0"; DIMENSIONS]))
            .contains("zero query vector")
    );
    assert!(refused("NEAREST TO chunk:c07 LIMIT 3", &parameters).contains("no vector current"));
    // A vector the query cannot measure fails it rather than dropping out.
    let memory_kind = parse("FROM record:note AT VALID 100 KNOWN HEAD NEAREST TO $q LIMIT 3");
    assert!(memory_kind.is_err());
}
