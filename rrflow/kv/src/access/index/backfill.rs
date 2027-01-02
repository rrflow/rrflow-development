//! Binding-schema validation, clearing and backfilling index entries.

use super::*;

pub(super) fn definitions_sha256(definitions: &[IndexCommitBindingDefinition]) -> Result<String> {
    let mut canonical = definitions.to_vec();
    canonical.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(digest::sha256_hex(&serde_json::to_vec(&canonical)?))
}

pub(super) fn validate_binding_schema(
    definition: &IndexCommitBindingDefinition,
    schema: &RuntimeSchemaRegistry,
) -> Result<()> {
    let record = schema.records.get(&definition.record_kind).ok_or_else(|| {
        Error::IndexConstraint(format!(
            "index {} references unknown record type {}",
            definition.id, definition.record_kind
        ))
    })?;
    for field in &definition.fields {
        let value_type = match field.as_str() {
            "id" | "kind" => RuntimeValueType::String,
            "valid_from" | "valid_to" => RuntimeValueType::Unsigned,
            _ => record
                .properties
                .get(field)
                .map(|property| property.value_type)
                .ok_or_else(|| {
                    Error::IndexConstraint(format!(
                        "index {} references untyped field {field:?}",
                        definition.id
                    ))
                })?,
        };
        if matches!(value_type, RuntimeValueType::List | RuntimeValueType::Map) {
            return Err(Error::IndexConstraint(format!(
                "index {} cannot encode non-scalar field {field:?}",
                definition.id
            )));
        }
        if matches!(definition.kind, IndexCommitBindingKind::Bm25)
            && value_type != RuntimeValueType::String
        {
            return Err(Error::IndexConstraint(format!(
                "BM25 index {} requires a string field",
                definition.id
            )));
        }
    }
    Ok(())
}

pub(super) fn clear_index_entries(
    transaction: &mut dyn StorageTransaction<crate::Error>,
    scope: &ScopeId,
    binding: &IndexCommitBinding,
) -> Result<()> {
    if matches!(binding.definition.kind, IndexCommitBindingKind::Bm25) {
        return super::super::lexical_index::clear(transaction, scope, &binding.definition.id);
    }
    if !matches!(
        binding.definition.kind,
        IndexCommitBindingKind::Scalar { .. }
    ) {
        return Ok(());
    }
    let space = scalar_space(binding.definition.kind);
    let prefix = keyspaces::runtime_index_entry_prefix(space, scope, &binding.definition.id);
    let entries = scan_space_bounded(
        &*transaction,
        space,
        &prefix,
        MAX_INDEX_ENTRIES_PER_DEFINITION + 1,
    )?;
    if entries.len() > MAX_INDEX_ENTRIES_PER_DEFINITION {
        return Err(Error::IndexConstraint(format!(
            "index {} exceeds {MAX_INDEX_ENTRIES_PER_DEFINITION} removable entries",
            binding.definition.id
        )));
    }
    for (key, _) in entries {
        transaction.delete(checked_key(space, &key)?)?;
    }
    Ok(())
}

pub(super) fn backfill_index_entries(
    transaction: &mut dyn StorageTransaction<crate::Error>,
    binding: &IndexCommitBinding,
) -> Result<()> {
    if let Some(config) = &binding.definition.lexical {
        return backfill_postings(transaction, binding, config);
    }
    let records = bound_records(&*transaction, binding)?;
    let source_cursor = read_sequence(transaction, &keyspaces::runtime_cursor_key())?;
    if matches!(
        binding.definition.kind,
        IndexCommitBindingKind::Scalar { unique: true }
    ) {
        validate_unique_records(
            &binding.definition.id,
            &binding.definition.fields,
            &records.iter().collect::<Vec<_>>(),
        )?;
    }
    put_scalar_entries(transaction, binding, &records, source_cursor)
}

/// Every current record of the kind a binding indexes, refused past the bound.
pub(super) fn bound_records(
    reader: &(impl super::super::reader::AccessRead + ?Sized),
    binding: &IndexCommitBinding,
) -> Result<Vec<RuntimeRecord>> {
    let records = scan_space_bounded(
        reader,
        keyspaces::RUNTIME_RECORDS,
        &bound_records_prefix(binding),
        MAX_INDEX_BACKFILL_RECORDS + 1,
    )?;
    if records.len() > MAX_INDEX_BACKFILL_RECORDS {
        return Err(Error::IndexConstraint(format!(
            "index {} backfill exceeds {MAX_INDEX_BACKFILL_RECORDS} records",
            binding.definition.id
        )));
    }
    decode_records(records)
}

fn bound_records_prefix(binding: &IndexCommitBinding) -> Vec<u8> {
    keyspaces::runtime_kind_prefix(
        keyspaces::RUNTIME_RECORDS,
        &binding.scope,
        &binding.definition.record_kind,
    )
}

fn decode_records(
    stored: impl IntoIterator<Item = (Vec<u8>, Vec<u8>)>,
) -> Result<Vec<RuntimeRecord>> {
    stored
        .into_iter()
        .map(|(_, bytes)| serde_json::from_slice(&bytes).map_err(Error::from))
        .collect()
}

/// One scalar index entry for each of `records`. No uniqueness check.
fn put_scalar_entries(
    transaction: &mut dyn StorageTransaction<crate::Error>,
    binding: &IndexCommitBinding,
    records: &[RuntimeRecord],
    source_cursor: u64,
) -> Result<()> {
    let space = scalar_space(binding.definition.kind);
    for record in records {
        let row = source_row(record, &binding.definition.fields);
        if matches!(
            binding.definition.kind,
            IndexCommitBindingKind::Scalar { unique: true }
        ) && row.values.contains(&RuntimeValue::Null)
        {
            continue;
        }
        let entry = ScalarIndexEntry {
            index_id: binding.definition.id.clone(),
            record: record.reference.clone(),
            values: row.values.clone(),
            valid_from: row.valid_from,
            valid_to: row.valid_to,
            source_cursor,
        };
        put_json(
            transaction,
            space,
            &keyspaces::runtime_index_entry_key(
                space,
                &binding.scope,
                &binding.definition.id,
                &row.values,
                &record.reference,
                row.valid_from,
            )?,
            &entry,
        )?;
    }
    Ok(())
}

/// Indexes one page of the records `binding` covers: at most `limit` of them
/// from `from` on. Returns where the next page starts, or `None` when its
/// table is done. A restore fills an index
/// this way, a page to a transaction, because every record at once does not
/// fit one. Uniqueness is not checked: the records are a copy of ones that
/// were admitted under the same index.
pub(crate) fn backfill_index_page(
    transaction: &mut dyn StorageTransaction<crate::Error>,
    binding: &IndexCommitBinding,
    from: Option<&[u8]>,
    limit: usize,
) -> Result<Option<Vec<u8>>> {
    binding.validate()?;
    let prefix = bound_records_prefix(binding);
    let page = match from {
        Some(from) => scan_space_bounded_from(
            &*transaction,
            keyspaces::RUNTIME_RECORDS,
            &prefix,
            from,
            limit + 1,
        )?,
        None => scan_space_bounded(
            &*transaction,
            keyspaces::RUNTIME_RECORDS,
            &prefix,
            limit + 1,
        )?,
    };
    let next = (page.len() > limit).then(|| page[limit].0.clone());
    let records = decode_records(page.into_iter().take(limit))?;
    if let Some(config) = &binding.definition.lexical {
        put_postings(transaction, binding, config, &records)?;
    } else {
        let source_cursor = read_sequence(transaction, &keyspaces::runtime_cursor_key())?;
        put_scalar_entries(transaction, binding, &records, source_cursor)?;
    }
    Ok(next)
}
