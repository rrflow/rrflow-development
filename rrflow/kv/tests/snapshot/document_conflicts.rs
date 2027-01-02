use super::*;
use rrflow_core::{RuntimePropertySchema, RuntimeRetirement, RuntimeValue, RuntimeValueType};
use rrflow_kv::{ControlTransition, Repositories};

fn put(read: &ReadStamp, id: &str, valid_from: u64, code: Option<&str>) -> DataTransaction {
    let mut commit = item(&read.scope, read.commit_cursor, id);
    let RuntimeMutation::Record { record } = &mut commit.mutations[0] else {
        unreachable!("item is a record fixture")
    };
    record.valid_from = valid_from;
    if let Some(code) = code {
        record
            .properties
            .insert("code".into(), RuntimeValue::String(code.into()));
    }
    DataTransaction::new(read.clone(), commit).unwrap()
}

#[test]
fn later_knowledge_conflicts_on_the_same_identity_across_valid_times_and_retirement() {
    let store = RrflowMxStore::new();
    let runtime = store.runtime();
    let scope = ScopeId::new("instance:historical-writers").unwrap();
    runtime.commit(&bootstrap(&scope, 0)).unwrap();
    runtime.commit(&item(&scope, 1, "left")).unwrap();
    runtime.commit(&item(&scope, 2, "right")).unwrap();
    let before = runtime.read_stamp(&scope).unwrap();
    runtime
        .commit_data_transaction(&put(&before, "left", 50, None))
        .unwrap();
    assert!(matches!(
        runtime.commit_data_transaction(&put(&before, "left", 102, None)),
        Err(Error::RuntimeConflict {
            expected: 3,
            actual: 4
        })
    ));
    let accepted = runtime
        .commit_data_transaction(&put(&before, "right", 102, None))
        .unwrap();
    assert_eq!(accepted.last_cursor, 5);
    let unstamped = item(&scope, before.commit_cursor, "unrelated");
    assert!(matches!(
        runtime.commit(&unstamped),
        Err(Error::RuntimeConflict {
            expected: 3,
            actual: 5
        })
    ));
    // An event is an appended fact: it overwrites nothing, so it is admitted.
    let event = DataTransaction::new(before.clone(), pulse(&scope, before.commit_cursor)).unwrap();
    assert_eq!(
        runtime.commit_data_transaction(&event).unwrap().last_cursor,
        6
    );

    let before_retirement = runtime.read_stamp(&scope).unwrap();
    let mut retire = item(&scope, 6, "left");
    retire.mutations = vec![RuntimeMutation::Retire {
        retirement: RuntimeRetirement {
            model: RuntimeLogicalModel::Relational,
            reference: RuntimeRef::new("item", "left").unwrap(),
            effective_at: 120,
        },
    }];
    runtime.commit(&retire).unwrap();
    assert!(matches!(
        runtime.commit_data_transaction(&put(&before_retirement, "left", 130, None)),
        Err(Error::RuntimeConflict {
            expected: 6,
            actual: 7
        })
    ));
}

#[test]
fn disjoint_writers_cannot_publish_the_same_unique_value() {
    let store = RrflowMxStore::new();
    let runtime = store.runtime();
    let scope = ScopeId::new("instance:unique-writers").unwrap();
    let mut setup = bootstrap(&scope, 0);
    let RuntimeMutation::Schema { registry } = &mut setup.mutations[0] else {
        unreachable!("bootstrap is a schema fixture")
    };
    let rule = registry
        .records
        .get_mut(&RuntimeType::new("item").unwrap())
        .unwrap();
    rule.properties.insert(
        "code".into(),
        RuntimePropertySchema::required(RuntimeValueType::String),
    );
    rule.unique_properties.insert("code".into());
    runtime.commit(&setup).unwrap();
    let read = runtime.read_stamp(&scope).unwrap();
    runtime
        .commit_data_transaction(&put(&read, "one", 1, Some("shared")))
        .unwrap();
    let error = runtime
        .commit_data_transaction(&put(&read, "two", 1, Some("shared")))
        .unwrap_err();
    assert!(
        matches!(error, Error::Core(rrflow_core::Error::InvalidRuntime { reason }) if reason.contains("not unique"))
    );
    assert_eq!(runtime.cursor().unwrap(), 2);
}

#[test]
fn disjoint_documents_require_the_original_schema_and_catalogue() {
    let store = RrflowMxStore::new();
    let runtime = store.runtime();
    let scope = ScopeId::new("instance:catalogue-writers").unwrap();
    runtime.commit(&bootstrap(&scope, 0)).unwrap();
    let before_schema = runtime.read_stamp(&scope).unwrap();
    let mut update = bootstrap(&scope, 1);
    let RuntimeMutation::Schema { registry } = &mut update.mutations[0] else {
        unreachable!("bootstrap is a schema fixture")
    };
    registry.revision = 2;
    runtime.commit(&update).unwrap();
    assert!(matches!(
        runtime.commit_data_transaction(&put(&before_schema, "first", 20, None)),
        Err(Error::RuntimeConflict {
            expected: 1,
            actual: 2
        })
    ));
    let before_catalogue = runtime.read_stamp(&scope).unwrap();
    runtime.commit(&item(&scope, 2, "other")).unwrap();
    store
        .control()
        .commit_catalog(
            &scope,
            &ControlTransition {
                key: "server/state/catalogue/document-writers".into(),
                expected: None,
                replacement: Some(b"ready".to_vec()),
                at: 103,
                actor: "test".into(),
                action: "catalogue.ensure".into(),
                request_id: "catalogue-writers".into(),
                operation_id: "catalogue-writers".into(),
            },
        )
        .unwrap();
    assert!(matches!(
        runtime.commit_data_transaction(&put(&before_catalogue, "second", 20, None)),
        Err(Error::RuntimeConflict {
            expected: 2,
            actual: 3
        })
    ));
    assert_eq!(runtime.cursor().unwrap(), 3);
}

pub(super) fn link(read: &ReadStamp, id: &str, from: &str, to: &str) -> DataTransaction {
    let mut commit = item(&read.scope, read.commit_cursor, "unused");
    commit.mutations = vec![RuntimeMutation::Relation {
        relation: rrflow_core::RuntimeRelation {
            reference: RuntimeRef::new("link", id).unwrap(),
            from: RuntimeRef::new("item", from).unwrap(),
            to: RuntimeRef::new("item", to).unwrap(),
            valid_from: 102,
            valid_to: None,
            properties: RuntimeProperties::new(),
        },
    }];
    DataTransaction::new(read.clone(), commit).unwrap()
}

pub(super) fn retire(
    read: &ReadStamp,
    model: RuntimeLogicalModel,
    kind: &str,
    id: &str,
) -> DataTransaction {
    let mut commit = item(&read.scope, read.commit_cursor, "unused");
    commit.mutations = vec![RuntimeMutation::Retire {
        retirement: RuntimeRetirement {
            model,
            reference: RuntimeRef::new(kind, id).unwrap(),
            effective_at: 120,
        },
    }];
    DataTransaction::new(read.clone(), commit).unwrap()
}

pub(super) fn linked_scope(runtime: &rrflow_kv::RuntimeRepository<'_>, name: &str) -> ScopeId {
    let scope = ScopeId::new(name).unwrap();
    let mut setup = bootstrap(&scope, 0);
    let RuntimeMutation::Schema { registry } = &mut setup.mutations[0] else {
        unreachable!("bootstrap is a schema fixture")
    };
    registry
        .define_relation_table(
            RuntimeType::new("link").unwrap(),
            rrflow_core::RuntimeRelationSchema {
                from: std::collections::BTreeSet::from([RuntimeType::new("item").unwrap()]),
                to: std::collections::BTreeSet::from([RuntimeType::new("item").unwrap()]),
                ..rrflow_core::RuntimeRelationSchema::default()
            },
        )
        .unwrap();
    runtime.commit(&setup).unwrap();
    for (cursor, id) in ["a", "b", "c"].into_iter().enumerate() {
        runtime
            .commit(&item(&scope, cursor as u64 + 1, id))
            .unwrap();
    }
    scope
}

/// A writer that read before other writers published is admitted for every
/// kind of write that touches nothing they wrote: a relation, a removal, an
/// event and a claim, not only a document.
#[test]
fn writers_of_different_things_do_not_conflict_whatever_they_write() {
    let store = RrflowMxStore::new();
    let runtime = store.runtime();
    let scope = linked_scope(&runtime, "instance:disjoint-writers");
    let before = runtime.read_stamp(&scope).unwrap();
    // Another writer keeps publishing, as indexing does.
    runtime.commit(&item(&scope, 4, "indexed-one")).unwrap();
    runtime.commit(&item(&scope, 5, "indexed-two")).unwrap();

    runtime
        .commit_data_transaction(&link(&before, "a-b", "a", "b"))
        .unwrap();
    runtime
        .commit_data_transaction(&retire(
            &before,
            RuntimeLogicalModel::Relational,
            "item",
            "c",
        ))
        .unwrap();
    let mut claim = item(&scope, before.commit_cursor, "unused");
    claim.mutations = vec![RuntimeMutation::Claim {
        claim: rrflow_core::Claim::new(
            rrflow_core::Subject::new("a").unwrap(),
            rrflow_core::Predicate::new("status").unwrap(),
            "decided",
            100,
            100,
            rrflow_core::Producer {
                actor: "agent:snapshot-test".into(),
                on_behalf_of: None,
                session: None,
            },
        ),
    }];
    runtime
        .commit_data_transaction(&DataTransaction::new(before.clone(), claim.clone()).unwrap())
        .unwrap();
    assert_eq!(runtime.cursor().unwrap(), 9);
    // A second claim about the same subject and predicate, from the same read,
    // would replace what the first one says without having seen it.
    let RuntimeMutation::Claim { claim: second } = &mut claim.mutations[0] else {
        unreachable!("claim is a claim fixture")
    };
    second.object = "undecided".into();
    assert!(matches!(
        runtime.commit_data_transaction(&DataTransaction::new(before.clone(), claim).unwrap()),
        Err(Error::RuntimeConflict {
            expected: 4,
            actual: 9
        })
    ));
}

/// A vector computed from a record belongs to what the record held when it was
/// read. The record changed since: the vector is refused, and computed again.
/// A change of another record does not disturb it, and a vector supplied as it
/// is, without an origin, depends on nothing its subject says.
#[test]
fn a_vector_computed_from_a_record_needs_that_record_as_it_was_read() {
    let store = RrflowMxStore::new();
    let runtime = store.runtime();
    let scope = linked_scope(&runtime, "instance:computed-vectors");
    let mut tables = item(&scope, runtime.cursor().unwrap(), "unused");
    let mut registry = runtime.schema(&scope).unwrap().unwrap();
    registry.revision += 1;
    registry.migration = "add vectors".into();
    registry.tables.insert(
        RuntimeType::new("embedding").unwrap(),
        rrflow_core::RuntimeTableSchema::schemaless(RuntimeLogicalModel::Vector),
    );
    tables.mutations = vec![RuntimeMutation::Schema { registry }];
    runtime.commit(&tables).unwrap();

    let before = runtime.read_stamp(&scope).unwrap();
    runtime
        .commit_data_transaction(&put(&before, "a", 102, None))
        .unwrap();
    let vector = |subject: &str, computed: bool| {
        let mut commit = item(&scope, before.commit_cursor, "unused");
        commit.mutations = vec![RuntimeMutation::Vector {
            vector: rrflow_core::RuntimeVector {
                reference: RuntimeRef::new("embedding", subject).unwrap(),
                subject: RuntimeRef::new("item", subject).unwrap(),
                collection: rrflow_core::VectorCollectionAddress {
                    collection_id: "items".into(),
                    vector_name: "body".into(),
                },
                field: "body".into(),
                valid_from: 102,
                valid_to: None,
                value: rrflow_core::VectorValue::Dense {
                    values: vec![1.0, 0.0],
                },
                provenance: computed.then(|| rrflow_core::EmbeddingProvenance {
                    source_digest: "11".repeat(32),
                    model: "test".into(),
                    model_digest: "22".repeat(32),
                    dimensions: 2,
                    normalization: rrflow_core::VectorNormalization::UnitL2,
                    generation_parameters: RuntimeProperties::new(),
                }),
                properties: RuntimeProperties::new(),
            },
        }];
        DataTransaction::new(before.clone(), commit).unwrap()
    };
    let written = runtime.cursor().unwrap();
    assert!(matches!(
        runtime.commit_data_transaction(&vector("a", true)),
        Err(Error::RuntimeConflict { .. })
    ));
    assert_eq!(runtime.cursor().unwrap(), written);
    runtime.commit_data_transaction(&vector("b", true)).unwrap();
    runtime
        .commit_data_transaction(&vector("a", false))
        .unwrap();
    assert_eq!(runtime.cursor().unwrap(), written + 2);
}

/// The first writer of one thing wins whatever its kind, and a write that
/// replaces what every writer depends on still needs the head.
#[test]
fn the_second_writer_of_one_thing_conflicts_whatever_it_writes() {
    let store = RrflowMxStore::new();
    let runtime = store.runtime();
    let scope = linked_scope(&runtime, "instance:same-thing-writers");
    let before = runtime.read_stamp(&scope).unwrap();

    runtime
        .commit_data_transaction(&link(&before, "a-b", "a", "b"))
        .unwrap();
    // The same relation, from the same read, pointing elsewhere.
    assert!(matches!(
        runtime.commit_data_transaction(&link(&before, "a-b", "a", "c")),
        Err(Error::RuntimeConflict {
            expected: 4,
            actual: 5
        })
    ));
    // A removal of something written after the read.
    assert!(matches!(
        runtime.commit_data_transaction(&retire(
            &before,
            RuntimeLogicalModel::GraphRelation,
            "link",
            "a-b"
        )),
        Err(Error::RuntimeConflict { .. })
    ));
    // A document another writer removed after the read.
    runtime
        .commit_data_transaction(&retire(
            &before,
            RuntimeLogicalModel::Relational,
            "item",
            "c",
        ))
        .unwrap();
    assert!(matches!(
        runtime.commit_data_transaction(&put(&before, "c", 130, None)),
        Err(Error::RuntimeConflict { .. })
    ));
    // A relation to it is refused at the head, where it no longer exists.
    let mut late = link(&before, "b-c", "b", "c");
    let RuntimeMutation::Relation { relation } = &mut late.commit.mutations[0] else {
        unreachable!("link is a relation fixture")
    };
    relation.valid_from = 130;
    let refused = runtime.commit_data_transaction(&late);
    assert!(
        matches!(&refused, Err(Error::DanglingRuntimeReference(reason)) if reason.contains("unavailable endpoint item/c")),
        "{refused:?}"
    );
    // A table is added from the older read: nobody replaced the schema since.
    let current = runtime.schema(&scope).unwrap().unwrap();
    let grown = |name: &str| {
        let mut registry = current.clone();
        registry.revision = current.revision + 1;
        registry.migration = format!("add {name}");
        registry
            .define_record_table(
                RuntimeType::new(name).unwrap(),
                RuntimeLogicalModel::Relational,
                rrflow_core::RuntimeRecordSchema::default(),
            )
            .unwrap();
        let mut commit = item(&scope, before.commit_cursor, "unused");
        commit.mutations = vec![RuntimeMutation::Schema { registry }];
        DataTransaction::new(before.clone(), commit).unwrap()
    };
    runtime.commit_data_transaction(&grown("note")).unwrap();
    // A second replacement from the same read lost to the first.
    assert!(matches!(
        runtime.commit_data_transaction(&grown("memo")),
        Err(Error::RuntimeConflict { .. })
    ));
    // And a writer that read before the tables changed validates again.
    assert!(matches!(
        runtime.commit_data_transaction(&put(&before, "a", 140, None)),
        Err(Error::RuntimeConflict { .. })
    ));
    assert_eq!(runtime.cursor().unwrap(), 7);
}
