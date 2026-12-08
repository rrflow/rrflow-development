//! H-11a engram organisation through the public engine operations.

use super::*;
use std::collections::BTreeMap;

use rrd_contract::{
    ChangeMutationSnapshot, DataReference, DataSchema, ReadChangefeed, ReadDataSchema,
    ReadDataSnapshot,
};
use rrflow_core::{RuntimeSchemaRegistry, RuntimeType};

fn canonical(value: &str) -> CanonicalId {
    CanonicalId::new(value).unwrap()
}

fn kind(value: &str) -> RuntimeType {
    RuntimeType::new(value).unwrap()
}

fn scope() -> String {
    format!("instance:{}", instance().as_str())
}

/// Revision 1 places `invoice` in `billing`; revision 2 moves it to the
/// nested `invoices` domain and tags the kind.
fn registry(revision: u64) -> DataSchema {
    let mut statements = String::from(
        "TABLE invoice document SCHEMALESS;\n\
         TABLE customer document SCHEMALESS;\n\
         DOMAIN billing TITLE \"Billing\";\n\
         DOMAIN invoices TITLE \"Invoices\" PARENT billing;\n",
    );
    if revision == 1 {
        statements.push_str("KIND invoice IN DOMAIN billing;\n");
    } else {
        statements.push_str(
            "KIND invoice IN DOMAIN invoices;\n\
             CATEGORY lifecycle TITLE \"Lifecycle\" TARGETS kinds_and_records CARDINALITY single;\n\
             TAG lifecycle active TITLE \"Active\";\n\
             KIND invoice TAG lifecycle active;\n",
        );
    }
    DataSchema {
        revision,
        migration: format!("organise billing, revision {revision}"),
        statements,
    }
}

/// The catalogue a schema's rrflowQL text describes, so two spellings of
/// one catalogue compare equal.
fn catalogue(schema: &DataSchema) -> RuntimeSchemaRegistry {
    rrflow_ql::parse_schema(&schema.statements, schema.revision, &schema.migration).unwrap()
}

fn commit(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    mutations: Vec<TransactionMutation>,
    at: u64,
    suffix: &str,
) -> super::super::Result<rrd_contract::CommitReceipt> {
    let transaction = engine.begin_transaction(
        &lease.session_id,
        &lease.token,
        &BeginTransaction {
            scope: canonical("data"),
            timeout_ms: 1_000,
        },
        &mutation_context(
            &id(&format!("organisation-begin-{suffix}")),
            &format!("request-organisation-begin-{suffix}"),
            &format!("operation-organisation-begin-{suffix}"),
        ),
        at,
    )?;
    let request = CommitTransaction {
        operation_sha256: rrd_contract::transaction_operation_sha256(&mutations),
        mutations,
    };
    engine.commit_transaction(
        &lease.session_id,
        &lease.token,
        &transaction.transaction_id,
        &id(&format!("organisation-commit-{suffix}")),
        &request,
        at,
        &format!("request-organisation-commit-{suffix}"),
        &format!("operation-organisation-commit-{suffix}"),
    )
}

fn session(engine: &RrdEngine, suffix: &str) -> rrd_contract::SessionLease {
    engine
        .create_session(
            &session_request(5_000, 4),
            &id(&format!("organisation-session-{suffix}")),
            1_000,
            &format!("request-organisation-session-{suffix}"),
            &format!("operation-organisation-session-{suffix}"),
        )
        .unwrap()
}

fn current_schema(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    suffix: &str,
) -> RuntimeSchemaRegistry {
    let snapshot = engine
        .read_data_schema(
            &lease.session_id,
            &lease.token,
            &ReadDataSchema {
                scope: scope(),
                max_storage_keys: 64,
            },
            1_500,
            &format!("request-organisation-schema-{suffix}"),
            &format!("operation-organisation-schema-{suffix}"),
        )
        .unwrap();
    snapshot.validate().unwrap();
    catalogue(&snapshot.schema.unwrap())
}

#[test]
fn organisation_commits_moves_reads_back_and_survives_reopen() {
    let (root, engine) = isolated_engine();
    let lease = session(&engine, "first");
    let invoice = DataReference {
        kind: canonical("invoice"),
        id: canonical("alpha"),
    };
    commit(
        &engine,
        &lease,
        vec![
            TransactionMutation::PutSchema {
                schema: registry(1),
            },
            TransactionMutation::PutRecord {
                reference: invoice.clone(),
                valid_from: 1_100,
                valid_to: None,
                properties: BTreeMap::new(),
            },
        ],
        1_100,
        "install",
    )
    .unwrap();
    let installed = current_schema(&engine, &lease, "installed");
    assert_eq!(installed, catalogue(&registry(1)));
    assert_eq!(
        installed.organisation.domain_of_kind(&kind("invoice")),
        "billing"
    );
    assert_eq!(
        installed.organisation.domain_of_kind(&kind("customer")),
        "default"
    );

    // Moving the kind is one schema revision; no record mutation is written.
    commit(
        &engine,
        &lease,
        vec![TransactionMutation::PutSchema {
            schema: registry(2),
        }],
        1_200,
        "move",
    )
    .unwrap();
    let moved = current_schema(&engine, &lease, "moved");
    assert_eq!(moved, catalogue(&registry(2)));
    assert_eq!(
        moved.organisation.domain_of_kind(&kind("invoice")),
        "invoices"
    );

    // Each committed registry, and so each organisation, stays readable at
    // its own cursor.
    let changes = engine
        .read_changefeed(
            &lease.session_id,
            &lease.token,
            &ReadChangefeed {
                scope: scope(),
                after_cursor: 0,
                limit: 16,
            },
            1_300,
            "request-organisation-changes",
            "operation-organisation-changes",
        )
        .unwrap();
    let schemas = changes
        .changes
        .iter()
        .filter_map(|change| match &change.mutation {
            ChangeMutationSnapshot::Data {
                mutation: TransactionMutation::PutSchema { schema },
            } => Some(catalogue(schema)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        schemas,
        vec![catalogue(&registry(1)), catalogue(&registry(2))]
    );
    let records = changes
        .changes
        .iter()
        .filter(|change| {
            matches!(
                &change.mutation,
                ChangeMutationSnapshot::Data {
                    mutation: TransactionMutation::PutRecord { .. }
                }
            )
        })
        .count();
    assert_eq!(records, 1, "moving a kind rewrites no record");

    let snapshot = engine
        .read_data_snapshot(
            &lease.session_id,
            &lease.token,
            &ReadDataSnapshot {
                valid_at: 1_250,
                max_storage_keys: 64,
            },
            1_300,
            "request-organisation-snapshot",
            "operation-organisation-snapshot",
        )
        .unwrap();
    assert_eq!(snapshot.schema_revision, 2);
    assert!(snapshot.entries.iter().any(|entry| entry.target
        == rrd_contract::DataTarget::Reference {
            reference: invoice.clone()
        }));

    drop(engine);
    let reopened = RrdEngine::open(root.path(), instance(), TOKEN_KEY).unwrap();
    let lease = session(&reopened, "reopened");
    assert_eq!(
        current_schema(&reopened, &lease, "reopened"),
        catalogue(&registry(2))
    );
}

#[test]
fn an_invalid_organisation_commits_nothing() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "invalid");
    commit(
        &engine,
        &lease,
        vec![TransactionMutation::PutSchema {
            schema: registry(1),
        }],
        1_100,
        "valid",
    )
    .unwrap();
    let mut unknown = registry(2);
    unknown
        .statements
        .push_str("KIND customer IN DOMAIN shipping;\n");
    let error = commit(
        &engine,
        &lease,
        vec![TransactionMutation::PutSchema { schema: unknown }],
        1_200,
        "unknown-domain",
    )
    .unwrap_err();
    assert!(error.to_string().contains("unknown domain"), "{error}");
    assert_eq!(
        current_schema(&engine, &lease, "unchanged"),
        catalogue(&registry(1))
    );
}
