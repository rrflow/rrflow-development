use rrd_engine::{
    publish_traced_vector_artifact, publish_traced_vector_artifact_with_evidence,
    reopen_vector_runtime, reopen_vector_runtime_metadata, vector_artifact_catalog_entries,
};
use rrflow_core::{
    ProjectionId, RuntimeMutation, RuntimeProperties, RuntimeRef, RuntimeValue, RuntimeVector,
    ScopeId, VectorCollectionAddress, VectorValue,
};
use rrflow_db::DataRuntime;
use rrflow_kv::{LocalObjectStore, Repositories, RrflowKvStore, StorageEngine};
use rrflow_mx::RrflowMxStore;
use rrflow_vector::{
    HnswConfig, HnswIndex, ScoreMetric, TurboQuantBits, TurboQuantSegment, TurboQuantSegmentConfig,
    VectorCandidate, VectorRuntime, VECTOR_ARTIFACT_RECORD_TYPE,
};
use std::collections::BTreeSet;
use tempfile::tempdir;

fn scope() -> ScopeId {
    ScopeId::new("instance:vector-catalog").unwrap()
}

fn candidates() -> Vec<VectorCandidate> {
    let scope = scope();
    [[1.0, 0.0], [0.0, 1.0], [0.7, 0.3]]
        .into_iter()
        .enumerate()
        .map(|(index, values)| VectorCandidate {
            scope: scope.clone(),
            source_cursor: index as u64 + 1,
            vector: RuntimeVector {
                collection: VectorCollectionAddress {
                    collection_id: "documents".into(),
                    vector_name: "body".into(),
                },
                reference: RuntimeRef::new("embedding", format!("body-{index}")).unwrap(),
                subject: RuntimeRef::new("document", format!("doc-{index}")).unwrap(),
                field: "body".into(),
                valid_from: 1,
                valid_to: None,
                value: VectorValue::Dense {
                    values: values.to_vec(),
                },
                provenance: None,
                properties: RuntimeProperties::new(),
            },
        })
        .collect()
}

fn hnsw(candidates: Vec<VectorCandidate>) -> HnswIndex {
    hnsw_generation(candidates, 1)
}

fn hnsw_generation(candidates: Vec<VectorCandidate>, generation: u64) -> HnswIndex {
    HnswIndex::build(
        HnswConfig {
            id: ProjectionId::new("vector-hnsw-body").unwrap(),
            scope: scope(),
            field: "body".into(),
            dimensions: 2,
            metric: ScoreMetric::Dot,
            embedding_model: None,
            m: 2,
            ef_construction: 4,
            max_level: 3,
            seed: 7,
            filter_properties: BTreeSet::new(),
        },
        generation,
        3,
        candidates,
    )
    .unwrap()
}

#[test]
fn metadata_manifest_exposes_only_the_active_projection_generation() {
    let object_dir = tempdir().unwrap();
    let data = DataRuntime::new(
        RrflowMxStore::new(),
        LocalObjectStore::open(object_dir.path()).unwrap(),
    );
    let canonical = candidates();
    let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
    publish_traced_vector_artifact(
        &data,
        &mut runtime,
        0,
        hnsw_generation(canonical.clone(), 1).into(),
        "operator:catalog-test",
        100,
    )
    .unwrap();
    publish_traced_vector_artifact(
        &data,
        &mut runtime,
        1,
        hnsw_generation(canonical.clone(), 2).into(),
        "operator:catalog-test",
        200,
    )
    .unwrap();

    let manifest = reopen_vector_runtime_metadata(&data, &scope(), canonical).unwrap();
    assert_eq!(manifest.runtime.catalog().revision, 2);
    assert_eq!(manifest.bindings.len(), 1);
    let binding = manifest.bindings.values().next().unwrap();
    assert_eq!(binding.descriptor.stamp().generation, 2);
    assert_eq!(
        manifest
            .runtime
            .catalog()
            .entries
            .get(&binding.descriptor.stamp().id),
        Some(&binding.descriptor)
    );
}

fn turboquant(candidates: Vec<VectorCandidate>) -> TurboQuantSegment {
    TurboQuantSegment::build(
        TurboQuantSegmentConfig {
            id: ProjectionId::new("vector-turboquant-body").unwrap(),
            scope: scope(),
            field: "body".into(),
            dimensions: 2,
            metric: ScoreMetric::Dot,
            bits: TurboQuantBits::Bits2,
            seed: 13,
            embedding_model: None,
            filter_properties: BTreeSet::new(),
            estimator: rrflow_vector::TurboQuantEstimator::Mse,
        },
        1,
        3,
        candidates,
    )
    .unwrap()
}

#[test]
fn publication_atomically_binds_typed_record_object_and_serving_view() {
    let object_dir = tempdir().unwrap();
    let data = DataRuntime::new(
        RrflowMxStore::new(),
        LocalObjectStore::open(object_dir.path()).unwrap(),
    );
    let canonical = candidates();
    let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
    let published = publish_traced_vector_artifact(
        &data,
        &mut runtime,
        0,
        hnsw(canonical.clone()).into(),
        "operator:catalog-test",
        100,
    )
    .unwrap();

    assert_eq!(published.catalog_revision, 1);
    assert_eq!(runtime.catalog().revision, 1);
    let entries = vector_artifact_catalog_entries(data.engine(), &scope()).unwrap();
    assert_eq!(entries, vec![published.entry.clone()]);

    let changes = data
        .engine()
        .runtime()
        .changes_since(0, usize::MAX, Some(&scope()))
        .unwrap()
        .changes;
    let record_commit = changes.iter().find_map(|change| match &change.mutation {
        RuntimeMutation::Record { record }
            if record.reference.kind.as_str() == VECTOR_ARTIFACT_RECORD_TYPE =>
        {
            Some(change.commit_id.clone())
        }
        _ => None,
    });
    let object_commit = changes.iter().find_map(|change| match &change.mutation {
        RuntimeMutation::Object { object }
            if object.subject.as_ref()
                == Some(&published.entry.object.subject.clone().unwrap()) =>
        {
            Some(change.commit_id.clone())
        }
        _ => None,
    });
    assert_eq!(record_commit, Some(published.commit.commit_id.clone()));
    assert_eq!(object_commit, record_commit);

    let reopened = reopen_vector_runtime(&data, &scope(), canonical).unwrap();
    assert_eq!(reopened.catalog(), runtime.catalog());
}

#[test]
fn named_hnsw_publication_binds_source_and_emits_correlated_trace() {
    let object_dir = tempdir().unwrap();
    let data = DataRuntime::new(
        RrflowMxStore::new(),
        LocalObjectStore::open(object_dir.path()).unwrap(),
    );
    let canonical = candidates();
    let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
    let source = VectorCollectionAddress {
        collection_id: "documents".into(),
        vector_name: "body".into(),
    };
    let wrong = VectorCollectionAddress {
        collection_id: "foreign".into(),
        vector_name: "body".into(),
    };
    let before = data.engine().runtime().read_stamp(&scope()).unwrap();
    let receipt = || rrflow_vector::VectorArtifactOperationReceipt {
        idempotency_key: "source-binding-test".into(),
        operation_sha256: "11".repeat(32),
        source: None,
    };
    let rejected = publish_traced_vector_artifact_with_evidence(
        &data,
        &mut runtime,
        0,
        hnsw(canonical.clone()).into(),
        None,
        Some(receipt()),
        Some(wrong),
        "operator:catalog-test",
        99,
    );
    assert!(rejected.unwrap_err().to_string().contains("named source"));
    assert_eq!(
        data.engine().runtime().read_stamp(&scope()).unwrap(),
        before
    );
    assert_eq!(runtime.catalog().revision, 0);
    assert!(stored_files(object_dir.path()).is_empty());

    let published = publish_traced_vector_artifact_with_evidence(
        &data,
        &mut runtime,
        0,
        hnsw(canonical.clone()).into(),
        None,
        Some(receipt()),
        Some(source.clone()),
        "operator:catalog-test",
        100,
    )
    .unwrap();
    assert_eq!(published.entry.source(), Some(&source));
    let manifest = reopen_vector_runtime_metadata(&data, &scope(), canonical).unwrap();
    assert_eq!(
        manifest.bindings.values().next().unwrap().source.as_ref(),
        Some(&source)
    );
    let digest = rrflow_vector::vector_source_digest(&source).unwrap();
    let changes = data
        .engine()
        .runtime()
        .changes_since(0, usize::MAX, Some(&scope()))
        .unwrap();
    assert!(
        changes.changes.iter().any(|change| match &change.mutation {
            RuntimeMutation::Event { event } if event.kind.as_str() == "runtime_trace" => {
                let Some(RuntimeValue::List(links)) = event.properties.get("links") else {
                    return false;
                };
                links.iter().any(|link| {
                    matches!(link, RuntimeValue::Map(fields)
                if fields.get("kind") == Some(&RuntimeValue::String("source".into()))
                && fields.get("source_kind") == Some(&RuntimeValue::String("named_vector".into()))
                && fields.get("source_id") == Some(&RuntimeValue::String(digest.clone()))
                && fields.get("source_revision") == Some(&RuntimeValue::String("cursor:3".into())))
                })
            }
            _ => false,
        }),
        "the publication trace must identify the bound source and cursor"
    );
}

#[test]
fn generic_publication_rejects_turboquant_before_durable_or_serving_mutation() {
    let object_dir = tempdir().unwrap();
    let data = DataRuntime::new(
        RrflowMxStore::new(),
        LocalObjectStore::open(object_dir.path()).unwrap(),
    );
    let canonical = candidates();
    let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
    let error = publish_traced_vector_artifact(
        &data,
        &mut runtime,
        0,
        turboquant(canonical).into(),
        "operator:catalog-test",
        100,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("quantization artifact lifecycle"));
    assert_eq!(runtime.catalog().revision, 0);
    assert!(vector_artifact_catalog_entries(data.engine(), &scope())
        .unwrap()
        .is_empty());
}

#[test]
fn rrflow_kv_reopen_reconstructs_catalog_and_missing_bytes_fail_closed() {
    let root = tempdir().unwrap();
    let engine_path = root.path().join("engine");
    let object_path = root.path().join("objects");
    let canonical = candidates();
    let object_sha;
    {
        let data = DataRuntime::new(
            RrflowKvStore::open(&engine_path).unwrap(),
            LocalObjectStore::open(&object_path).unwrap(),
        );
        let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
        let publication = publish_traced_vector_artifact(
            &data,
            &mut runtime,
            0,
            hnsw(canonical.clone()).into(),
            "operator:catalog-test",
            100,
        )
        .unwrap();
        object_sha = publication.entry.object.sha256;
    }

    let reopened_data = DataRuntime::new(
        RrflowKvStore::open(&engine_path).unwrap(),
        LocalObjectStore::open(&object_path).unwrap(),
    );
    let reopened = reopen_vector_runtime(&reopened_data, &scope(), canonical.clone()).unwrap();
    assert_eq!(reopened.catalog().revision, 1);

    let key = rrflow_core::ObjectReference::canonical_key(&object_sha).unwrap();
    std::fs::remove_file(object_path.join(key)).unwrap();
    let error = reopen_vector_runtime(&reopened_data, &scope(), canonical)
        .unwrap_err()
        .to_string();
    assert!(error.contains("object") || error.contains("No such file"));
}

#[test]
fn authoritative_revision_conflict_does_not_mutate_a_fresh_serving_view() {
    let object_dir = tempdir().unwrap();
    let data = DataRuntime::new(
        RrflowMxStore::new(),
        LocalObjectStore::open(object_dir.path()).unwrap(),
    );
    let canonical = candidates();
    let artifact = hnsw(canonical.clone());
    let mut first = VectorRuntime::new(canonical.clone()).unwrap();
    publish_traced_vector_artifact(
        &data,
        &mut first,
        0,
        artifact.clone().into(),
        "operator:catalog-test",
        100,
    )
    .unwrap();

    let mut stale = VectorRuntime::new(canonical).unwrap();
    let error = publish_traced_vector_artifact(
        &data,
        &mut stale,
        0,
        artifact.into(),
        "operator:catalog-test",
        101,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("authoritative revision 1"));
    assert_eq!(stale.catalog().revision, 0);
}

fn published_entry<E: StorageEngine>(
    engine: E,
    object_path: &std::path::Path,
) -> rrflow_vector::VectorArtifactCatalogEntry {
    let data = DataRuntime::new(engine, LocalObjectStore::open(object_path).unwrap());
    let canonical = candidates();
    let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
    publish_traced_vector_artifact(
        &data,
        &mut runtime,
        0,
        hnsw(canonical).into(),
        "operator:catalog-test",
        100,
    )
    .unwrap()
    .entry
}

#[test]
fn catalog_publication_is_logically_identical_across_rrflow_mx_and_rrflow_kv() {
    let root = tempdir().unwrap();
    let memory = published_entry(RrflowMxStore::new(), &root.path().join("memory-objects"));
    let rrflow_kv = published_entry(
        RrflowKvStore::open(&root.path().join("rrflow-kv-engine")).unwrap(),
        &root.path().join("rrflow-kv-objects"),
    );
    assert_eq!(memory, rrflow_kv);
}

/// POAM-046: the public changefeed projects every identity the catalogue
/// writes, so the writer refuses one it could not project before any bytes are
/// stored.
#[test]
fn publication_refuses_an_identity_the_public_changefeed_cannot_project() {
    let object_dir = tempdir().unwrap();
    let data = DataRuntime::new(
        RrflowMxStore::new(),
        LocalObjectStore::open(object_dir.path()).unwrap(),
    );
    let canonical = candidates();
    // The grammar is in the type, so what is left to refuse is a projection id that is canonical
    // alone and too long once publication adds to it: first its object's name, then its record's.
    assert!(ProjectionId::new("vector:not:public").is_err());
    for length in [120, 128] {
        let mut runtime = VectorRuntime::new(canonical.clone()).unwrap();
        let artifact = HnswIndex::build(
            HnswConfig {
                id: ProjectionId::new("a".repeat(length)).unwrap(),
                scope: scope(),
                field: "body".into(),
                dimensions: 2,
                metric: ScoreMetric::Dot,
                embedding_model: None,
                m: 2,
                ef_construction: 4,
                max_level: 3,
                seed: 7,
                filter_properties: BTreeSet::new(),
            },
            1,
            3,
            canonical.clone(),
        )
        .unwrap();

        let error = publish_traced_vector_artifact(
            &data,
            &mut runtime,
            0,
            artifact.into(),
            "operator:catalog-test",
            100,
        )
        .unwrap_err()
        .to_string();

        assert!(error.contains("canonical id length"), "{error}");
        assert!(vector_artifact_catalog_entries(data.engine(), &scope())
            .unwrap()
            .is_empty());
        let stored = stored_files(object_dir.path());
        assert!(stored.is_empty(), "bytes were stored: {stored:?}");
    }
}

fn stored_files(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files
}
