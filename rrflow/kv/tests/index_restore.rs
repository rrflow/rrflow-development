//! A store whose index catalogue came back as a control record, as a restore
//! leaves it, gets its commit bindings and its indexes' contents back, filled
//! from the records it holds a page at a time.
use rrflow_core::{
    digest, ProjectionId, RuntimeCommit, RuntimeLogicalModel, RuntimeMutation,
    RuntimePropertySchema, RuntimeRecord, RuntimeRecordSchema, RuntimeRef, RuntimeSchemaRegistry,
    RuntimeType, RuntimeValue, RuntimeValueType, ScopeId,
};
use rrflow_kv::lexical::TermMatch;
use rrflow_kv::{
    ControlTransition, IndexCommitBindingDefinition, IndexCommitBindingKind, IndexLookup,
    LexicalQuery, LexicalSearch, Repositories, RrflowKvStore, StorageEngine,
};
use std::collections::{BTreeMap, BTreeSet};

/// More than two pages of the fill.
const NOTES: usize = 700;

fn scope() -> ScopeId {
    ScopeId::new("project:index-restore").unwrap()
}

fn definitions() -> Vec<IndexCommitBindingDefinition> {
    vec![
        IndexCommitBindingDefinition {
            id: ProjectionId::new("note-name").unwrap(),
            record_kind: RuntimeType::new("note").unwrap(),
            fields: vec!["name".into()],
            kind: IndexCommitBindingKind::Scalar { unique: false },
            configuration_sha256: digest::sha256_hex(b"note-name:scalar"),
            lexical: None,
        },
        IndexCommitBindingDefinition {
            id: ProjectionId::new("note-text").unwrap(),
            record_kind: RuntimeType::new("note").unwrap(),
            fields: vec!["text".into()],
            kind: IndexCommitBindingKind::Bm25,
            configuration_sha256: digest::sha256_hex(b"note-text:bm25"),
            lexical: Some(Default::default()),
        },
    ]
}

fn catalogue(expected: Option<Vec<u8>>) -> ControlTransition {
    ControlTransition {
        key: format!("server/state/index-catalogue/{}", scope()),
        expected,
        replacement: Some(br#"{"contract":"index-restore-test"}"#.to_vec()),
        at: 20,
        actor: "test:index-restore".into(),
        action: "index_catalogue.installed".into(),
        request_id: "request-index-restore".into(),
        operation_id: "operation-index-restore".into(),
    }
}

fn commit(engine: &dyn StorageEngine, mutations: Vec<RuntimeMutation>) -> rrflow_kv::Result<()> {
    let cursor = engine.runtime().cursor().unwrap();
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at: 10,
            actor: "test:index-restore".into(),
            expected_cursor: cursor,
            mutations,
        })
        .map(|_| ())
}

fn note(id: usize, name: &str, text: &str) -> RuntimeMutation {
    RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: RuntimeRef::new("note", format!("n{id:04}")).unwrap(),
            valid_from: 10,
            valid_to: None,
            properties: BTreeMap::from([
                ("name".into(), RuntimeValue::String(name.into())),
                ("text".into(), RuntimeValue::String(text.into())),
            ]),
        },
    }
}

fn schema(engine: &dyn StorageEngine) {
    let string = || RuntimePropertySchema::required(RuntimeValueType::String);
    let mut registry = RuntimeSchemaRegistry::empty(1, "index restore fixture");
    registry
        .define_record_table(
            RuntimeType::new("note").unwrap(),
            RuntimeLogicalModel::Document,
            RuntimeRecordSchema {
                properties: BTreeMap::from([("name".into(), string()), ("text".into(), string())]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    commit(engine, vec![RuntimeMutation::Schema { registry }]).unwrap();
}

fn notes(engine: &dyn StorageEngine) {
    for batch in (0..NOTES).collect::<Vec<_>>().chunks(50) {
        commit(
            engine,
            batch
                .iter()
                .map(|id| {
                    note(
                        *id,
                        &format!("group-{}", id % 7),
                        &format!(
                            "note {id} about {} and {}",
                            if id % 3 == 0 { "folding" } else { "indexing" },
                            if id % 11 == 0 { "restores" } else { "commits" }
                        ),
                    )
                })
                .collect(),
        )
        .unwrap();
    }
}

fn named(engine: &dyn StorageEngine, name: &str) -> BTreeSet<String> {
    let read = engine.runtime().read_stamp(&scope()).unwrap();
    match engine
        .runtime()
        .index_lookup(
            &read,
            &ProjectionId::new("note-name").unwrap(),
            &[RuntimeValue::String(name.into())],
            10,
            1_000,
        )
        .unwrap()
    {
        IndexLookup::Records { references, .. } => references
            .into_iter()
            .map(|reference| reference.id.to_string())
            .collect(),
        IndexLookup::NotApplicable(reason) => panic!("not applicable: {reason}"),
    }
}

fn searched(engine: &dyn StorageEngine, text: &str) -> Vec<(String, String)> {
    let read = engine.runtime().read_stamp(&scope()).unwrap();
    match engine
        .runtime()
        .lexical_search(
            &read,
            LexicalQuery {
                index: &ProjectionId::new("note-text").unwrap(),
                text,
                terms: TermMatch::All,
                valid_at: 10,
                top_k: NOTES,
                max_keys: 100_000,
            },
        )
        .unwrap()
    {
        LexicalSearch::Hits { hits, .. } => {
            let mut hits: Vec<_> = hits
                .into_iter()
                .map(|hit| (hit.record.id.to_string(), format!("{:.9}", hit.score)))
                .collect();
            hits.sort();
            hits
        }
        LexicalSearch::NotApplicable(reason) => panic!("not applicable: {reason}"),
    }
}

#[test]
fn a_restored_index_catalogue_gets_its_bindings_and_contents_back_in_pages() {
    let directory = tempfile::tempdir().unwrap();
    // Kept at every commit from the start: what the indexes should hold.
    let kept = RrflowKvStore::open(&directory.path().join("kept")).unwrap();
    schema(&kept);
    kept.control()
        .commit_catalog_with_index_bindings(&scope(), 1, &catalogue(None), &definitions())
        .unwrap();
    notes(&kept);

    // The same records, and the catalogue put back as a restore puts it.
    let restored = RrflowKvStore::open(&directory.path().join("restored")).unwrap();
    schema(&restored);
    notes(&restored);
    restored
        .control()
        .commit_catalog(&scope(), &catalogue(None))
        .unwrap();
    let refused = commit(&restored, vec![note(9_000, "late", "refused")]).unwrap_err();
    assert!(
        refused.to_string().contains("no atomic commit-binding set"),
        "{refused}"
    );

    let revision = restored
        .runtime()
        .read_stamp(&scope())
        .unwrap()
        .catalog_revision;
    let journal = restored.control().sequence().unwrap();
    assert!(restored
        .control()
        .restore_catalog_index_bindings(&scope(), 1, &definitions())
        .unwrap());
    // The catalogue is the one that was restored: neither its revision nor
    // the control journal moved.
    assert_eq!(
        restored
            .runtime()
            .read_stamp(&scope())
            .unwrap()
            .catalog_revision,
        revision
    );
    assert_eq!(restored.control().sequence().unwrap(), journal);

    for name in ["group-0", "group-3", "group-6", "nobody"] {
        assert_eq!(named(&restored, name), named(&kept, name), "{name}");
    }
    assert_eq!(named(&restored, "group-3").len(), NOTES / 7);
    for text in [
        "folding",
        "restores",
        "folding restores",
        "indexing commits",
    ] {
        let expected = searched(&kept, text);
        assert!(!expected.is_empty(), "{text}");
        assert_eq!(searched(&restored, text), expected, "{text}");
    }

    // It takes a write again, and the write is indexed.
    for store in [&restored, &kept] {
        commit(store, vec![note(9_001, "group-3", "written after folding")]).unwrap();
    }
    assert_eq!(named(&restored, "group-3"), named(&kept, "group-3"));
    assert_eq!(searched(&restored, "folding"), searched(&kept, "folding"));

    // Again, on a store that has its bindings: nothing is filled twice.
    assert!(restored
        .control()
        .restore_catalog_index_bindings(&scope(), 1, &definitions())
        .unwrap());
    assert_eq!(searched(&restored, "folding"), searched(&kept, "folding"));
    assert_eq!(named(&restored, "group-3"), named(&kept, "group-3"));
}
