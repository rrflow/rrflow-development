use super::*;
use rrd_contract::{DataSchemaSnapshot, DataTable, DataTableFamily, ReadDataSchema};
use rrflow_kv::{
    CurrentTable, Repositories, RuntimeReadBudget, RuntimeVersionedSource, TableStatistics,
};

impl RrdEngine {
    /// Read the native catalogue, and what commits keep about each table, at
    /// one authenticated stamp without scanning application data or the causal
    /// log. This administrative operation does not support filtered grants: a
    /// restricted principal must fail closed.
    #[allow(clippy::too_many_arguments)]
    pub fn read_data_schema(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ReadDataSchema,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<DataSchemaSnapshot> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize_resource_without_data_policy(
            session_id,
            token,
            SecurityAction::DiagnosticsRead,
            &self.instance_resource(),
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let store = SnapshotStore::capture(&self.storage)?;
        let read = store.runtime().read_stamp(&scope)?;
        let (direct, tables) = store.runtime().read_versioned_with_tables(
            &read,
            &[RuntimeVersionedSource::Schema],
            RuntimeReadBudget::new(u64::from(request.max_storage_keys))?,
        )?;
        let tables = tables.ok_or_else(|| {
            ServiceError::Storage("a snapshot's own stamp is not its newest state".into())
        })?;
        let schema = schema_of(&read, direct.changes)?;
        Ok(DataSchemaSnapshot {
            scope: request.scope.clone(),
            known_at_cursor: read.commit_cursor,
            read_manifest_sha256: read.manifest_id,
            schema: schema.as_ref().map(public_schema),
            tables: tables.iter().map(public_table).collect(),
            read_evidence: crate::runtime::public_read_evidence(direct.evidence)?,
        })
    }

    pub(super) fn schema_at_stamp(
        &self,
        read: &ReadStamp,
        max_storage_keys: u64,
    ) -> Result<(
        Option<rrflow_core::RuntimeSchemaRegistry>,
        rrflow_kv::RuntimeReadEvidence,
    )> {
        let direct = self.storage.runtime().read_versioned(
            read,
            &[RuntimeVersionedSource::Schema],
            RuntimeReadBudget::new(max_storage_keys)?,
        )?;
        Ok((schema_of(read, direct.changes)?, direct.evidence))
    }

    /// Counts every table again from its versions and compares what commits
    /// kept about it, and the copy of each row, with that.
    pub(in crate::engine) fn verify_tables(&self) -> Result<TableVerification> {
        let scope = ScopeId::new(format!("instance:{}", self.instance)).map_err(core_contract)?;
        let store = SnapshotStore::capture(&self.storage)?;
        let mut verification = TableVerification {
            counted: 0,
            differing: Vec::new(),
        };
        for table in store.runtime().tables(&scope)?.keys() {
            let recount = store.runtime().recount_table(&scope, table)?;
            verification.counted += 1;
            if !recount.agrees() {
                verification.differing.push(DifferingTable {
                    table: match table {
                        CurrentTable::Records(kind) => format!("record:{kind}"),
                        CurrentTable::Relations(kind) => format!("relation:{kind}"),
                    },
                    kept_rows: recount.kept.rows,
                    counted_rows: recount.counted.rows,
                    differing_rows: recount.differing,
                    first_differing: recount
                        .first_differing
                        .map(|row| format!("{}:{}", row.kind, row.id)),
                });
            }
        }
        Ok(verification)
    }

    /// Read every logical model through one catalogue revision, valid-time
    /// instant, authenticated log root, and transaction cursor.
    #[allow(clippy::too_many_arguments)]
    pub fn read_data_snapshot(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ReadDataSnapshot,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<DataSnapshot> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::QueryExecute,
            now,
            request_id,
            operation_id,
        )?;
        let scope = ScopeId::new(format!("instance:{}", self.instance)).map_err(core_contract)?;
        let key_budget = usize::try_from(request.max_storage_keys)
            .map_err(|_| ServiceError::Query("data snapshot key budget exceeds usize".into()))?;
        let snapshot =
            self.storage
                .runtime()
                .data_snapshot(&scope, request.valid_at, key_budget)?;

        public_data_snapshot(snapshot)
    }
}

/// The schema revision a stamp names, among the schema versions read at it.
fn schema_of(
    read: &ReadStamp,
    changes: Vec<rrflow_core::RuntimeChange>,
) -> Result<Option<rrflow_core::RuntimeSchemaRegistry>> {
    let schema = changes
        .into_iter()
        .rev()
        .find_map(|change| match change.mutation {
            RuntimeMutation::Schema { registry }
                if Some(registry.revision) == read.schema_revision =>
            {
                Some(registry)
            }
            _ => None,
        });
    if schema.as_ref().map(|schema| schema.revision) != read.schema_revision {
        return Err(ServiceError::Query(
            "stamped schema revision is unavailable".into(),
        ));
    }
    Ok(schema)
}

fn public_table((table, kept): (&CurrentTable, &TableStatistics)) -> DataTable {
    DataTable {
        family: match table {
            CurrentTable::Records(_) => DataTableFamily::Record,
            CurrentTable::Relations(_) => DataTableFamily::Relation,
        },
        kind: table.kind().to_string(),
        rows: kept.rows,
        bytes: kept.bytes,
        exact_from: kept.exact_from(),
        changed_at_cursor: kept.changed_at,
    }
}

pub(in crate::engine) fn public_data_snapshot(
    read: RuntimeDataSnapshotRead,
) -> Result<DataSnapshot> {
    let RuntimeDataSnapshotRead {
        read,
        selected_versions,
        read_evidence,
        snapshot,
    } = read;
    let mut entries = Vec::with_capacity(
        snapshot.records.len()
            + snapshot.relations.len()
            + snapshot.events.len()
            + snapshot.vectors.len()
            + snapshot.series.len()
            + snapshot.geo.len()
            + snapshot.objects.len(),
    );
    for entry in snapshot.records {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::Record {
                record: entry.value,
            },
        )?);
    }
    for entry in snapshot.relations {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::Relation {
                relation: entry.value,
            },
        )?);
    }
    for entry in snapshot.events {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::Event {
                event: entry.value.event,
            },
        )?);
    }
    for entry in snapshot.vectors {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::Vector {
                vector: entry.value,
            },
        )?);
    }
    for entry in snapshot.series {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::SeriesSample {
                sample: entry.value,
            },
        )?);
    }
    for entry in snapshot.geo {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::Geo { geo: entry.value },
        )?);
    }
    for entry in snapshot.objects {
        let reference = entry.value.reference.clone();
        entries.push(snapshot_entry(
            entry.model,
            reference,
            RuntimeMutation::Object {
                object: entry.value,
            },
        )?);
    }

    Ok(DataSnapshot {
        scope: snapshot.scope.to_string(),
        valid_at: snapshot.valid_at,
        known_at_cursor: snapshot.known_at_cursor,
        schema_revision: snapshot.schema_revision,
        read_manifest_sha256: read.manifest_id,
        selected_versions,
        read_evidence: crate::runtime::public_read_evidence(read_evidence)?,
        entries,
    })
}

fn snapshot_entry(
    model: RuntimeLogicalModel,
    reference: RuntimeRef,
    mutation: RuntimeMutation,
) -> Result<DataSnapshotEntry> {
    Ok(DataSnapshotEntry {
        model: public_logical_model(model),
        target: public_data_target(model, &reference)?,
        value: public_data_mutation(&mutation)?,
    })
}
