//! `rrflow verify --level full`, against the real executable.

use super::instances::{apply, plan_project};
use super::*;
use rrflow_core::{
    RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeProperties, RuntimeRecord,
    RuntimeRecordSchema, RuntimeRef, RuntimeSchemaRegistry, RuntimeType, RuntimeValue, ScopeId,
};
use rrflow_kv::{Repositories, RrflowKvStore, StorageEngine};
use rrflow_tx::Durability;

fn note(name: &str, word: &str) -> RuntimeRecord {
    RuntimeRecord {
        reference: RuntimeRef::new("note", name).unwrap(),
        valid_from: 100,
        valid_to: None,
        properties: RuntimeProperties::from([("word".into(), RuntimeValue::String(word.into()))]),
    }
}

/// Writes two notes as a project's own table, and returns where the store
/// holds the current copy of the first.
fn write_notes(store: &RrflowKvStore, scope: ScopeId) -> Vec<u8> {
    let snapshot = store.runtime().schema(&scope).unwrap();
    let revision = snapshot.as_ref().map_or(0, |registry| registry.revision);
    let mut registry = snapshot
        .unwrap_or_else(|| RuntimeSchemaRegistry::empty(revision + 1, "notes for verification"));
    registry.revision = revision + 1;
    registry
        .define_record_table(
            RuntimeType::new("note").unwrap(),
            RuntimeLogicalModel::Document,
            RuntimeRecordSchema {
                allow_additional_properties: true,
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    let mut mutations = vec![RuntimeMutation::Schema { registry }];
    for record in [note("a", "one"), note("b", "one")] {
        mutations.push(RuntimeMutation::Record { record });
    }
    store
        .runtime()
        .commit(&RuntimeCommit {
            scope,
            at: 100,
            actor: "test:verification".into(),
            expected_cursor: store.runtime().cursor().unwrap(),
            mutations,
        })
        .unwrap();
    let copy = serde_json::to_vec(&note("a", "one")).unwrap();
    let rows = store
        .begin_transaction()
        .unwrap()
        .scan(&[0], &[u8::MAX; 64], usize::MAX)
        .unwrap();
    let (key, _) = rows.into_iter().find(|(_, value)| *value == copy).unwrap();
    key
}

#[test]
fn full_verification_names_the_table_whose_rows_were_altered() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("state").join("instances");
    let installed = plan_project(root.path(), "alpha");
    let applied = apply(&installed, registry.to_str().unwrap(), false);
    assert_success(&applied, "install apply");
    let verify = |level: &str, options: &[&str]| {
        let mut arguments = options.to_vec();
        arguments.extend([
            "verify",
            "--project",
            installed.project_arg(),
            "--level",
            level,
        ]);
        invoke(&arguments)
    };

    let scope = ScopeId::new(format!("instance:{}", installed.instance_id)).unwrap();
    let locator = RrdEngine::read_project_locator(&installed.project).unwrap();
    let store_path = installed.project.join(&locator.storage_root);
    let store = RrflowKvStore::open_existing(&store_path).unwrap();
    let copy = write_notes(&store, scope);
    drop(store);

    let whole = verify("full", &["--json"]);
    assert_success(&whole, "full verification of a used store");
    let whole: serde_json::Value = serde_json::from_slice(&whole.stdout).unwrap();
    assert_eq!(whole["status"], "passed");
    assert!(whole["tables"]["counted"].as_u64().unwrap() >= 1);
    assert_eq!(whole["tables"]["differing"], serde_json::json!([]));

    // Past every commit, as damage or an intruder would.
    let store = RrflowKvStore::open_existing(&store_path).unwrap();
    let mut transaction = store.begin_transaction().unwrap();
    transaction
        .put(copy, serde_json::to_vec(&note("a", "two")).unwrap())
        .unwrap();
    transaction.commit(Durability::Authoritative).unwrap();
    drop(store);

    let quick = verify("quick", &["--json"]);
    assert_success(&quick, "quick verification reads no table");
    let quick: serde_json::Value = serde_json::from_slice(&quick.stdout).unwrap();
    assert!(quick.get("tables").is_none());
    let damaged = verify("full", &["--json"]);
    assert!(!damaged.status.success());
    let damaged: serde_json::Value = serde_json::from_slice(&damaged.stdout).unwrap();
    assert_eq!(damaged["status"], "failed");
    assert_eq!(
        damaged["tables"]["differing"],
        serde_json::json!([{
            "table": "record:note",
            "kept_rows": 2,
            "counted_rows": 2,
            "differing_rows": 1,
            "first_differing": "note:a",
        }])
    );
    let told = String::from_utf8(verify("full", &[]).stdout).unwrap();
    assert!(
        told.contains("record:note: 2 rows kept, 2 counted, 1 copies that are not the newest"),
        "{told}"
    );
}
