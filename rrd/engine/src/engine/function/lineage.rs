//! What follows what: each function and binding is a chain of revisions that a
//! removal does not break.

use super::super::*;
use rrd_contract::{FunctionLineage, FunctionLineageHead, ReadFunctionLineage};
use std::collections::BTreeSet;

/// The last revision of each name looked for, used or removed.
#[derive(Default)]
struct LatestRevisions {
    functions: BTreeMap<CanonicalId, FunctionDefinition>,
    bindings: BTreeMap<CanonicalId, TransactionFunctionBinding>,
}

impl RrdEngine {
    /// Where the next revision of each name begins. A client needs it to use a
    /// removed name again, which the current catalogue says nothing of.
    pub fn function_lineage(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ReadFunctionLineage,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<FunctionLineage> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::FunctionCatalogueRead,
            now,
            request_id,
            operation_id,
        )?;
        let current = self.load_current_function_catalogue()?;
        let latest =
            self.latest_revisions(&current, &request.functions, &request.transaction_bindings)?;
        let head = |revision, sha256| FunctionLineageHead { revision, sha256 };
        Ok(FunctionLineage {
            catalogue_revision: current.revision,
            functions: latest
                .functions
                .into_iter()
                .map(|(id, definition)| (id, head(definition.revision, definition.sha256())))
                .collect(),
            transaction_bindings: latest
                .bindings
                .into_iter()
                .map(|(id, binding)| (id, head(binding.revision, binding.sha256())))
                .collect(),
        })
    }

    pub(super) fn validate_definition_lineage(
        &self,
        current: &FunctionCatalogue,
        replacement: &FunctionCatalogue,
    ) -> Result<()> {
        let latest = self.latest_revisions(
            current,
            &replacement.functions.keys().cloned().collect(),
            &replacement.transaction_bindings.keys().cloned().collect(),
        )?;
        for (id, next) in &replacement.functions {
            validate_function_definition_successor(id, latest.functions.get(id), next)?;
        }
        for (id, next) in &replacement.transaction_bindings {
            validate_transaction_binding_successor(id, latest.bindings.get(id), next)?;
        }
        Ok(())
    }

    /// Reads back from `current` until every name is found, once for all of
    /// them. A name that never was costs the whole history.
    fn latest_revisions(
        &self,
        current: &FunctionCatalogue,
        functions: &BTreeSet<CanonicalId>,
        bindings: &BTreeSet<CanonicalId>,
    ) -> Result<LatestRevisions> {
        let mut latest = LatestRevisions::default();
        latest.take(current, functions, bindings);
        for revision in (1..current.revision).rev() {
            if latest.functions.len() == functions.len() && latest.bindings.len() == bindings.len()
            {
                break;
            }
            latest.take(
                &self.load_function_catalogue_revision(revision)?,
                functions,
                bindings,
            );
        }
        Ok(latest)
    }
}

impl LatestRevisions {
    /// Keeps what `catalogue` holds of the names no later one held.
    fn take(
        &mut self,
        catalogue: &FunctionCatalogue,
        functions: &BTreeSet<CanonicalId>,
        bindings: &BTreeSet<CanonicalId>,
    ) {
        for id in functions {
            if let Some(definition) = catalogue.functions.get(id) {
                self.functions
                    .entry(id.clone())
                    .or_insert_with(|| definition.clone());
            }
        }
        for id in bindings {
            if let Some(binding) = catalogue.transaction_bindings.get(id) {
                self.bindings
                    .entry(id.clone())
                    .or_insert_with(|| binding.clone());
            }
        }
    }
}

fn validate_function_definition_successor(
    id: &CanonicalId,
    previous: Option<&FunctionDefinition>,
    next: &FunctionDefinition,
) -> Result<()> {
    match previous {
        Some(previous) if previous == next => Ok(()),
        Some(previous)
            if previous.revision.checked_add(1) == Some(next.revision)
                && next.predecessor_sha256.as_deref() == Some(previous.sha256().as_str()) =>
        {
            Ok(())
        }
        Some(_) => Err(ServiceError::Contract(format!(
            "function definition {id} does not extend its latest immutable revision"
        ))),
        None if next.revision == 1 && next.predecessor_sha256.is_none() => Ok(()),
        None => Err(ServiceError::Contract(format!(
            "new function definition {id} must begin at revision one"
        ))),
    }
}

fn validate_transaction_binding_successor(
    id: &CanonicalId,
    previous: Option<&TransactionFunctionBinding>,
    next: &TransactionFunctionBinding,
) -> Result<()> {
    match previous {
        Some(previous) if previous == next => Ok(()),
        Some(previous)
            if previous.revision.checked_add(1) == Some(next.revision)
                && next.predecessor_sha256.as_deref() == Some(previous.sha256().as_str()) =>
        {
            Ok(())
        }
        Some(_) => Err(ServiceError::Contract(format!(
            "transaction function binding {id} does not extend its latest immutable revision"
        ))),
        None if next.revision == 1 && next.predecessor_sha256.is_none() => Ok(()),
        None => Err(ServiceError::Contract(format!(
            "new transaction function binding {id} must begin at revision one"
        ))),
    }
}
