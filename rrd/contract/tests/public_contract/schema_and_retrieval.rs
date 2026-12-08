//! Engram organisation, public schemas, data retirement, retrieval and embeddings.

use super::*;

/// The wire carries a catalogue as rrflowQL text. The contract bounds it;
/// rrflowQL reads it and the schema authority judges it.
#[test]
pub(super) fn schema_travels_as_bounded_rrflowql_text() {
    let schema = DataSchema {
        revision: 1,
        migration: "freeze public catalogue".into(),
        statements: "DOMAIN knowledge TITLE \"Knowledge\";\n\
                     TABLE document document;\n\
                     TABLE kv key_value SCHEMALESS;\n\
                     KIND document IN DOMAIN knowledge;\n"
            .into(),
    };
    let mutation = TransactionMutation::PutSchema {
        schema: schema.clone(),
    };
    mutation.validate().unwrap();
    let encoded = serde_json::to_value(&mutation).unwrap();
    assert_eq!(encoded["mutation"], "put_schema");
    assert_eq!(encoded["schema"]["statements"], schema.statements.as_str());
    let decoded: TransactionMutation = serde_json::from_value(encoded.clone()).unwrap();
    assert_eq!(decoded, mutation);

    for (broken, expected) in [
        (
            DataSchema {
                revision: 0,
                ..schema.clone()
            },
            "positive revision",
        ),
        (
            DataSchema {
                migration: " ".into(),
                ..schema.clone()
            },
            "positive revision",
        ),
        (
            DataSchema {
                statements: " ".into(),
                ..schema.clone()
            },
            "requires rrflowQL schema statements",
        ),
        (
            DataSchema {
                statements: "TABLE a document;\0".into(),
                ..schema.clone()
            },
            "NUL",
        ),
        (
            DataSchema {
                statements: "x".repeat(MAX_DATA_SCHEMA_BYTES + 1),
                ..schema.clone()
            },
            "at most",
        ),
    ] {
        let error = TransactionMutation::PutSchema { schema: broken }
            .validate()
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(expected),
            "{error} does not say {expected:?}"
        );
    }

    // The structured catalogue is gone from the wire: it no longer decodes.
    let mut structured = encoded;
    structured["schema"] = serde_json::json!({
        "revision": 1,
        "migration": "old shape",
        "tables": {"document": {"model": "document", "mode": "schemaless"}}
    });
    assert!(serde_json::from_value::<TransactionMutation>(structured).is_err());
}

#[test]
pub(super) fn data_retirement_targets_are_model_typed_and_event_cursor_addressed() {
    let document = DataTarget::Reference {
        reference: DataReference {
            kind: CanonicalId::new("document").unwrap(),
            id: CanonicalId::new("alpha").unwrap(),
        },
    };
    TransactionMutation::RetireData {
        model: DataLogicalModel::Document,
        target: document.clone(),
        effective_at: 10,
    }
    .validate()
    .unwrap();
    let event = DataTarget::Event {
        kind: CanonicalId::new("observed").unwrap(),
        cursor: 7,
    };
    let retirement = TransactionMutation::RetireData {
        model: DataLogicalModel::Event,
        target: event,
        effective_at: 10,
    };
    retirement.validate().unwrap();
    assert_eq!(
        serde_json::from_value::<TransactionMutation>(serde_json::to_value(&retirement).unwrap())
            .unwrap(),
        retirement
    );
    assert!(TransactionMutation::RetireData {
        model: DataLogicalModel::Event,
        target: document,
        effective_at: 10,
    }
    .validate()
    .is_err());
    assert!(TransactionMutation::RetireData {
        model: DataLogicalModel::Vector,
        target: DataTarget::Event {
            kind: CanonicalId::new("observed").unwrap(),
            cursor: 7,
        },
        effective_at: 10,
    }
    .validate()
    .is_err());
    assert!(ReadDataSnapshot {
        valid_at: 10,
        max_storage_keys: 1,
    }
    .validate()
    .is_ok());
    assert!(ReadDataSnapshot {
        valid_at: 0,
        max_storage_keys: 0,
    }
    .validate()
    .is_err());
}

#[test]
pub(super) fn recursive_retrieval_contract_is_strict_bounded_and_multimodal() {
    let nearest = |using: &str, query: VectorSearchQuery| RetrievalQuery::Nearest {
        using: CanonicalId::new(using).unwrap(),
        query,
        filter: None,
        mode: VectorSearchMode::Exact,
    };
    let request = ExecuteRetrievalQuery {
        scope: "instance:alpha".into(),
        valid_at: 10,
        collection_id: CanonicalId::new("documents").unwrap(),
        query: RetrievalQuery::Fusion {
            prefetch: vec![
                RetrievalPrefetch {
                    query: Box::new(nearest(
                        "dense",
                        VectorSearchQuery::Dense {
                            values: vec![1.0, 0.0],
                        },
                    )),
                    limit: 4,
                },
                RetrievalPrefetch {
                    query: Box::new(nearest(
                        "sparse",
                        VectorSearchQuery::Sparse {
                            dimensions: 8,
                            indices: vec![1, 6],
                            values: vec![0.5, 0.75],
                        },
                    )),
                    limit: 4,
                },
            ],
            fusion: RetrievalFusion::ReciprocalRank {
                rank_constant: 60,
                weights_millionths: vec![1_000_000, 750_000],
            },
        },
        result_shape: RetrievalResultShape::Groups {
            property: CanonicalId::new("category").unwrap(),
            max_groups: 2,
            hits_per_group: 2,
        },
        limit: 2,
        candidate_limit: 4,
        max_storage_keys: 10_000,
    };
    request.validate().unwrap();
    let encoded = serde_json::to_value(&request).unwrap();
    assert_eq!(
        serde_json::from_value::<ExecuteRetrievalQuery>(encoded.clone()).unwrap(),
        request
    );
    let mut unknown = encoded;
    unknown
        .as_object_mut()
        .unwrap()
        .insert("middleware".into(), serde_json::json!(true));
    assert!(serde_json::from_value::<ExecuteRetrievalQuery>(unknown).is_err());

    let mut wrong_weights = request.clone();
    let RetrievalQuery::Fusion { fusion, .. } = &mut wrong_weights.query else {
        unreachable!()
    };
    let RetrievalFusion::ReciprocalRank {
        weights_millionths, ..
    } = fusion;
    weights_millionths.pop();
    assert!(wrong_weights.validate().is_err());

    let mut oversized_prefetch = request;
    let RetrievalQuery::Fusion { prefetch, .. } = &mut oversized_prefetch.query else {
        unreachable!()
    };
    prefetch[0].limit = 5;
    assert!(oversized_prefetch.validate().is_err());
}

#[test]
pub(super) fn public_embedding_contract_is_bounded_strict_and_collection_addressed() {
    let input = EmbeddingInput {
        id: CanonicalId::new("query-text").unwrap(),
        media_type: "text/plain".into(),
        bytes: b"source-grounded inference".to_vec(),
    };
    let batch = GenerateEmbeddings {
        scope: "instance:alpha".into(),
        backend_id: "rrflow:feature-hash:cpu:v1".into(),
        network_policy: EmbeddingNetworkPolicy::Deny,
        inputs: vec![input.clone()],
    };
    batch.validate().unwrap();
    let encoded = serde_json::to_value(&batch).unwrap();
    assert_eq!(
        serde_json::from_value::<GenerateEmbeddings>(encoded.clone()).unwrap(),
        batch
    );
    let mut unknown = encoded;
    unknown["provider_api_key"] = serde_json::json!("must-not-cross-contract");
    assert!(serde_json::from_value::<GenerateEmbeddings>(unknown).is_err());

    let request = EmbedAndSearchVectors {
        scope: "instance:alpha".into(),
        backend_id: batch.backend_id,
        network_policy: EmbeddingNetworkPolicy::Deny,
        input,
        valid_at: 10,
        collection_id: CanonicalId::new("documents").unwrap(),
        vector_name: CanonicalId::new("body").unwrap(),
        filter: None,
        top_k: 4,
        mode: VectorSearchMode::Exact,
        max_storage_keys: 10_000,
    };
    request.validate().unwrap();
    let mut invalid = request;
    invalid.input.bytes.clear();
    assert!(invalid.validate().is_err());
}
