use super::*;

pub(super) struct QueryTransactionIntent<'a> {
    pub(super) sha256: &'a str,
    statements: &'a [rrflow_ql::SchemaStatement],
    /// The write statements of a program that commits. A program that
    /// cancels writes nothing, so it carries none and none is lowered.
    writes: &'a [rrflow_ql::WriteStatement],
}

impl QueryTransactionIntent<'_> {
    /// True when binding reads table and field names for write statements,
    /// which only a principal that may commit them is told about.
    pub(super) fn lowers_writes(&self) -> bool {
        !self.writes.is_empty()
    }
}

/// What a program's statements lowered into at one read stamp: its schema
/// revision, then one mutation for each write statement, in written order.
#[derive(Default)]
pub(super) struct BoundQueryIntent {
    schema: Option<TransactionMutation>,
    writes: Vec<TransactionMutation>,
}

impl RrdEngine {
    /// Lowers the program's statements at `read`. Write statements bind to
    /// the revision the program's own schema statements make, or else to the
    /// schema at the stamp, and become the mutations a typed binding carries.
    pub(super) fn bind_query_intent(
        &self,
        read: &ReadStamp,
        intent: Option<&QueryTransactionIntent<'_>>,
    ) -> Result<BoundQueryIntent> {
        let Some(intent) =
            intent.filter(|intent| !intent.statements.is_empty() || !intent.writes.is_empty())
        else {
            return Ok(BoundQueryIntent::default());
        };
        let current = if read.schema_revision.is_some() {
            self.schema_at_stamp(read, self.engram_configuration.query.max_storage_keys)?
                .0
        } else {
            None
        };
        let revision = if intent.statements.is_empty() {
            None
        } else {
            Some(
                rrflow_ql::schema_revision(intent.statements, current.as_ref())
                    .map_err(|error| ServiceError::Query(error.to_string()))?,
            )
        };
        let writes = rrflow_ql::bind_writes(intent.writes, revision.as_ref().or(current.as_ref()))
            .map_err(|error| ServiceError::Query(error.to_string()))?
            .iter()
            .map(|bound| {
                let mutation =
                    public_data_mutation(bound.mutation()).map_err(|error| match error {
                        ServiceError::Changefeed(reason) => ServiceError::Query(reason),
                        other => other,
                    })?;
                mutation
                    .validate()
                    .map_err(|error| ServiceError::Query(error.to_string()))?;
                Ok(mutation)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(BoundQueryIntent {
            schema: revision.map(|revision| TransactionMutation::PutSchema {
                schema: public_schema(&revision),
            }),
            writes,
        })
    }

    /// Execute a bounded rrflowQL mutation program through the canonical
    /// session transaction authority. Parsing and binding complete before a
    /// transaction is opened; publication remains one existing runtime commit.
    pub fn execute_query_transaction(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ExecuteQueryTransaction,
        context: &RequestContext,
        now: u64,
    ) -> Result<QueryTransactionResult> {
        request
            .validate()
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        context
            .validate(true)
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let expected_scope = format!("instance:{}", self.instance);
        if request.scope != expected_scope {
            return Err(ServiceError::WrongScope);
        }
        let program = rrflow_ql::parse_transaction_program(&request.program)
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        let expected = program
            .bindings()
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>();
        let supplied = request
            .mutation_bindings
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        if supplied != expected {
            let missing = expected.difference(&supplied).cloned().collect::<Vec<_>>();
            let extra = supplied.difference(&expected).cloned().collect::<Vec<_>>();
            return Err(ServiceError::Query(format!(
                "query transaction bindings disagree with the program; missing={missing:?} extra={extra:?}"
            )));
        }
        let supplied = program
            .bindings()
            .map(|binding| {
                request
                    .mutation_bindings
                    .get(binding)
                    .cloned()
                    .expect("exact binding set was checked")
            })
            .collect::<Vec<_>>();
        // A write statement is lowered only for a program that commits: a
        // program that cancels writes nothing.
        let writes = match program.disposition {
            rrflow_ql::TransactionDisposition::Commit => {
                program.writes().cloned().collect::<Vec<_>>()
            }
            rrflow_ql::TransactionDisposition::Cancel => Vec::new(),
        };
        let canonical_program = program.canonical();
        let program_sha256 = digest::sha256_hex(canonical_program.as_bytes());
        let bound_sha256 = transaction_operation_sha256(&supplied);
        let intent_sha256 = operation_digest(&(canonical_program.as_str(), bound_sha256.as_str()))?;
        let outer_idempotency = context
            .idempotency_key
            .as_ref()
            .expect("mutating request context was validated");
        let begin_context = query_transaction_context(
            context,
            outer_idempotency,
            "begin",
            outer_idempotency.as_str(),
        )?;
        let (lease, bound) = self.begin_transaction_with_intent(
            session_id,
            token,
            &BeginTransaction {
                scope: CanonicalId::new("data").expect("static transaction scope is valid"),
                timeout_ms: request.timeout_ms,
            },
            &begin_context,
            now,
            Some(QueryTransactionIntent {
                sha256: &intent_sha256,
                statements: &program.schema,
                writes: &writes,
            }),
        )?;
        let mutation_count =
            u64::try_from(program.mutations.len() + usize::from(!program.schema.is_empty()))
                .map_err(|_| ServiceError::Query("mutation count exceeds u64".into()))?;
        match program.disposition {
            rrflow_ql::TransactionDisposition::Commit => {
                let commit_key = query_transaction_id(
                    "commit-key",
                    &[outer_idempotency.as_str(), &program_sha256],
                )?;
                let lowered = !program.schema.is_empty() || !writes.is_empty();
                let receipt = if lease.state == TransactionState::Committed && lowered {
                    self.committed_receipt(
                        session_id,
                        token,
                        &lease.transaction_id,
                        &commit_key,
                        now,
                    )?
                } else {
                    // Statements are lowered only for an open lease. One
                    // that closed without committing has nothing to
                    // commit, and its statements are not lowered again.
                    if !writes.is_empty() && lease.state != TransactionState::Open {
                        return Err(ServiceError::TransactionClosed);
                    }
                    let mutations = program_mutations(&program, bound, supplied)?;
                    let mutation_sha256 = transaction_operation_sha256(&mutations);
                    let commit_request = CommitTransaction {
                        operation_sha256: mutation_sha256,
                        mutations,
                    };
                    self.commit_transaction(
                        session_id,
                        token,
                        &lease.transaction_id,
                        &commit_key,
                        &commit_request,
                        now,
                        query_transaction_id(
                            "commit-request",
                            &[context.request_id.as_str(), &program_sha256],
                        )?
                        .as_str(),
                        query_transaction_id(
                            "commit-operation",
                            &[context.operation_id.as_str(), &program_sha256],
                        )?
                        .as_str(),
                    )?
                };
                Ok(QueryTransactionResult {
                    canonical_program,
                    transaction_id: lease.transaction_id,
                    read_cursor: lease.read_cursor,
                    state: TransactionState::Committed,
                    mutation_count,
                    commit: Some(receipt),
                })
            }
            rrflow_ql::TransactionDisposition::Cancel => {
                let abort_context = query_transaction_context(
                    context,
                    outer_idempotency,
                    "cancel",
                    &program_sha256,
                )?;
                let aborted = self.abort_transaction(
                    session_id,
                    token,
                    &lease.transaction_id,
                    &AbortTransaction {},
                    &abort_context,
                    now,
                )?;
                Ok(QueryTransactionResult {
                    canonical_program,
                    transaction_id: aborted.transaction_id,
                    read_cursor: aborted.read_cursor,
                    state: aborted.state,
                    mutation_count,
                    commit: None,
                })
            }
        }
    }

    /// The stored receipt of a transaction that already committed under
    /// `idempotency_key`, marked as a replay. Used where a caller cannot
    /// rebuild the exact mutation list it committed, such as a schema program
    /// lowered against the schema that its own commit replaced.
    fn committed_receipt(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        transaction_id: &CorrelationId,
        idempotency_key: &CorrelationId,
        now: u64,
    ) -> Result<CommitReceipt> {
        let (_bytes, state) = self.load_authenticated(session_id, token)?;
        self.authorize_session_policy(&state, SecurityAction::TransactionCommit, now)?;
        let record = self
            .transaction_record(&state, transaction_id)?
            .ok_or(ServiceError::TransactionNotFound)?;
        if record.lease.state != TransactionState::Committed {
            return Err(ServiceError::TransactionClosed);
        }
        let intent = record
            .commit_intent
            .as_ref()
            .ok_or(ServiceError::TransactionClosed)?;
        if intent.idempotency_key != *idempotency_key {
            return Err(ServiceError::IdempotencyConflict);
        }
        let mut stored = record
            .commit_receipt
            .ok_or(ServiceError::TransactionClosed)?;
        stored.idempotent_replay = true;
        Ok(stored)
    }
}

/// The one mutation list a program commits: its schema revision, then each
/// `MUTATE` binding and each lowered write statement in written order.
fn program_mutations(
    program: &rrflow_ql::TransactionProgram,
    bound: BoundQueryIntent,
    supplied: Vec<TransactionMutation>,
) -> Result<Vec<TransactionMutation>> {
    let mut supplied = supplied.into_iter();
    let mut lowered = bound.writes.into_iter();
    let mut mutations = Vec::with_capacity(program.mutations.len() + 1);
    mutations.extend(bound.schema);
    for mutation in &program.mutations {
        let next = match mutation {
            rrflow_ql::ProgramMutation::Binding(_) => supplied.next(),
            rrflow_ql::ProgramMutation::Write(_) => lowered.next(),
        };
        mutations.push(next.ok_or_else(|| {
            ServiceError::Query("a transaction program statement was not lowered".into())
        })?);
    }
    Ok(mutations)
}

fn query_transaction_context(
    parent: &RequestContext,
    outer_idempotency: &CorrelationId,
    phase: &str,
    intent: &str,
) -> Result<RequestContext> {
    Ok(RequestContext {
        request_id: query_transaction_id(phase, &[parent.request_id.as_str(), intent])?,
        operation_id: query_transaction_id(phase, &[parent.operation_id.as_str(), intent])?,
        idempotency_key: Some(query_transaction_id(
            phase,
            &[outer_idempotency.as_str(), intent],
        )?),
        deadline_unix_ms: parent.deadline_unix_ms,
    })
}

fn query_transaction_id(label: &str, values: &[&str]) -> Result<CorrelationId> {
    let mut bytes = b"rrflow-query-transaction-v1\0".to_vec();
    bytes.extend_from_slice(label.as_bytes());
    for value in values {
        bytes.extend_from_slice(&(value.len() as u64).to_be_bytes());
        bytes.extend_from_slice(value.as_bytes());
    }
    CorrelationId::new(format!("{label}:{}", digest::sha256_hex(&bytes)))
        .map_err(|error| ServiceError::Contract(error.to_string()))
}
