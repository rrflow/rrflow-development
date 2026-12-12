//! A session's life: created, bound to a principal, renewed and closed.

use super::*;

pub(in crate::engine) mod authorization;
pub(in crate::engine) mod state;

impl RrdEngine {
    pub fn create_session(
        &self,
        request: &CreateSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        if self.security_enforced()? {
            return Err(ServiceError::Unauthenticated);
        }
        self.create_session_bound(
            request,
            idempotency_key,
            None,
            None,
            now,
            request_id,
            operation_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_authenticated_session(
        &self,
        principal_id: &CanonicalId,
        credential: &[u8],
        request: &CreateSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        let authorization =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone())
                .authenticate_and_authorize(
                    principal_id,
                    credential,
                    SecurityAction::SessionCreate,
                    &self.instance_resource(),
                    now,
                )?;
        self.create_session_bound(
            request,
            idempotency_key,
            Some(principal_id.clone()),
            Some(authorization.credential_revision),
            now,
            request_id,
            operation_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_jwt_authenticated_session(
        &self,
        jwt: &str,
        signing_key: &[u8],
        request: &CreateSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        let repository =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone());
        let principal_id = repository.authenticate_jwt(jwt, signing_key, now)?;
        let authorization = repository.authorize_principal(
            &principal_id,
            SecurityAction::SessionCreate,
            &self.instance_resource(),
            now,
        )?;
        self.create_session_bound(
            request,
            idempotency_key,
            Some(principal_id),
            Some(authorization.credential_revision),
            now,
            request_id,
            operation_id,
        )
    }

    /// Creates a session from a third-party identity only after the adapter
    /// has cryptographically verified its assertion. RRD resolves the exact
    /// persisted issuer/subject/audience binding and still applies the current
    /// SessionCreate policy.
    #[allow(clippy::too_many_arguments)]
    pub fn create_verified_identity_session(
        &self,
        issuer: &str,
        subject: &str,
        audience: &str,
        request: &CreateSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        let repository =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone());
        let principal_id = repository.resolve_verified_identity(issuer, subject, audience, now)?;
        let authorization = repository.authorize_principal(
            &principal_id,
            SecurityAction::SessionCreate,
            &self.instance_resource(),
            now,
        )?;
        self.create_session_bound(
            request,
            idempotency_key,
            Some(principal_id),
            Some(authorization.credential_revision),
            now,
            request_id,
            operation_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn create_session_bound(
        &self,
        request: &CreateSession,
        idempotency_key: &CorrelationId,
        principal_id: Option<CanonicalId>,
        principal_credential_revision: Option<u64>,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        request
            .limits
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let operation_sha256 = operation_digest(request)?;
        let session_id = self.keyed_id("session", &[idempotency_key.as_str()])?;
        let token = self.session_token(&session_id, 0)?;
        let key = session_key(&self.instance, &session_id);
        if let Some(bytes) = self.storage.control().get(&key)? {
            let state = decode_session(&bytes)?;
            if state.principal_id != principal_id
                || state.principal_credential_revision != principal_credential_revision
            {
                return Err(ServiceError::IdempotencyConflict);
            }
            return self.replay_created_session(state, idempotency_key, &operation_sha256);
        }
        let idle_expires = now
            .checked_add(request.limits.idle_timeout_ms)
            .ok_or_else(|| ServiceError::Contract("session idle expiry overflow".into()))?;
        let absolute_expires = now
            .checked_add(request.limits.absolute_timeout_ms)
            .ok_or_else(|| ServiceError::Contract("session absolute expiry overflow".into()))?;
        let lease = SessionLease {
            session_id: session_id.clone(),
            token: token.clone(),
            issued_at_unix_ms: now,
            idle_expires_at_unix_ms: idle_expires,
            absolute_expires_at_unix_ms: absolute_expires,
            limits: request.limits.clone(),
        };
        let state = SessionState {
            format_version: SESSION_STATE_FORMAT,
            terminal_transaction_format: session_transactions::terminal_transaction_format(),
            session_id: session_id.clone(),
            principal_id,
            principal_credential_revision,
            status: SessionStatus::Active,
            issued_at_unix_ms: now,
            idle_expires_at_unix_ms: idle_expires,
            absolute_expires_at_unix_ms: absolute_expires,
            limits: request.limits.clone(),
            creation_idempotency_key: idempotency_key.clone(),
            creation_operation_sha256: operation_sha256,
            creation_idle_expires_at_unix_ms: idle_expires,
            token_sha256: digest::sha256_hex(token.as_str().as_bytes()),
            token_generation: 0,
            renewals: BTreeMap::new(),
            closure: None,
            transactions: BTreeMap::new(),
        };
        self.storage.control().commit(&ControlTransition {
            key: session_key(&self.instance, &session_id),
            expected: None,
            replacement: Some(serde_json::to_vec(&state).map_err(contract_json)?),
            at: now,
            actor: "rrd-engine".into(),
            action: "session.created".into(),
            request_id: request_id.into(),
            operation_id: operation_id.into(),
        })?;
        Ok(lease)
    }

    pub(in crate::engine) fn invocation_session_principal(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        operation: RrdOperation,
        context: &RequestContext,
        now: u64,
    ) -> Result<(Option<CanonicalId>, Option<u64>)> {
        let key = session_key(&self.instance, session_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SessionNotFound)?;
        let mut state = decode_session(&bytes)?;
        let presented_sha256 = digest::sha256_hex(token.as_str().as_bytes());
        let idempotency_key = context.idempotency_key.as_ref();
        let authenticated_replay = match operation {
            RrdOperation::SessionRenew => idempotency_key
                .and_then(|key| state.renewals.get(key))
                .is_some_and(|renewal| renewal.previous_token_sha256 == presented_sha256),
            RrdOperation::SessionClose => state.closure.as_ref().is_some_and(|closure| {
                Some(&closure.idempotency_key) == idempotency_key
                    && closure.previous_token_sha256 == presented_sha256
            }),
            _ => false,
        };
        if authenticated_replay {
            return Ok((state.principal_id, state.principal_credential_revision));
        }
        if state.token_sha256 != presented_sha256 {
            return Err(ServiceError::Unauthenticated);
        }
        self.require_active_or_expire(
            session_id,
            bytes,
            &mut state,
            now,
            context.request_id.as_str(),
            context.operation_id.as_str(),
        )?;
        Ok((state.principal_id, state.principal_credential_revision))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn renew_session(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &RenewSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        let _transaction_guard = self.admit_transaction(request, request_id, operation_id)?;
        let operation_sha256 = operation_digest(request)?;
        let key = session_key(&self.instance, session_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SessionNotFound)?;
        let mut state = decode_session(&bytes)?;
        self.authorize_session_policy(&state, SecurityAction::SessionRenew, now)?;
        let presented_sha256 = digest::sha256_hex(token.as_str().as_bytes());
        if let Some(accepted) = state.renewals.get(idempotency_key) {
            if accepted.operation_sha256 != operation_sha256
                || accepted.previous_token_sha256 != presented_sha256
            {
                return Err(ServiceError::IdempotencyConflict);
            }
            return self.session_lease(
                &state,
                accepted.token_generation,
                accepted.idle_expires_at_unix_ms,
            );
        }
        if state.renewals.len() >= MAX_SESSION_RENEWALS {
            return Err(ServiceError::RenewalQuota);
        }
        if state.token_sha256 != presented_sha256 {
            return Err(ServiceError::Unauthenticated);
        }
        self.require_active_or_expire(
            session_id,
            bytes.clone(),
            &mut state,
            now,
            request_id,
            operation_id,
        )?;
        let previous_token_sha256 = state.token_sha256.clone();
        state.token_generation = state
            .token_generation
            .checked_add(1)
            .ok_or_else(|| ServiceError::Contract("session token generation overflow".into()))?;
        let token = self.session_token(session_id, state.token_generation)?;
        state.token_sha256 = digest::sha256_hex(token.as_str().as_bytes());
        touch_session(&mut state, now);
        state.renewals.insert(
            idempotency_key.clone(),
            RenewalRecord {
                operation_sha256,
                previous_token_sha256,
                token_generation: state.token_generation,
                idle_expires_at_unix_ms: state.idle_expires_at_unix_ms,
            },
        );
        let lease = lease_from_state(&state, token, state.idle_expires_at_unix_ms);
        self.replace_session(
            session_id,
            bytes,
            &mut state,
            now,
            "session.renewed",
            request_id,
            operation_id,
        )?;
        Ok(lease)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn close_session(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &CloseSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionTermination> {
        let _transaction_guard = self.admit_transaction(request, request_id, operation_id)?;
        let operation_sha256 = operation_digest(request)?;
        let key = session_key(&self.instance, session_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SessionNotFound)?;
        let mut state = decode_session(&bytes)?;
        self.authorize_session_policy(&state, SecurityAction::SessionClose, now)?;
        let presented_sha256 = digest::sha256_hex(token.as_str().as_bytes());
        if let Some(closure) = &state.closure {
            if closure.idempotency_key != *idempotency_key
                || closure.operation_sha256 != operation_sha256
                || closure.previous_token_sha256 != presented_sha256
            {
                return Err(ServiceError::IdempotencyConflict);
            }
            self.release_session_storage_cursors(session_id)?;
            return Ok(termination(state.session_id, closure, true));
        }
        if state.token_sha256 != presented_sha256 {
            return Err(ServiceError::Unauthenticated);
        }
        self.require_active_or_expire(
            session_id,
            bytes.clone(),
            &mut state,
            now,
            request_id,
            operation_id,
        )?;
        if state.transactions.values().any(|transaction| {
            transaction.lease.state == TransactionState::Open && transaction.commit_intent.is_some()
        }) {
            return Err(ServiceError::CommitInProgress);
        }
        let mut affected = 0_u16;
        for transaction in state.transactions.values_mut() {
            if transaction.lease.state == TransactionState::Open {
                transaction.lease.state = TransactionState::Aborted;
                affected = affected.saturating_add(1);
            }
        }
        state.status = SessionStatus::Closed;
        let closure = ClosureRecord {
            idempotency_key: idempotency_key.clone(),
            operation_sha256,
            previous_token_sha256: presented_sha256,
            ended_at_unix_ms: now,
            affected_open_transactions: affected,
        };
        state.closure = Some(closure.clone());
        self.replace_session(
            session_id,
            bytes,
            &mut state,
            now,
            "session.closed",
            request_id,
            operation_id,
        )?;
        self.release_session_storage_cursors(session_id)?;
        Ok(termination(session_id.clone(), &closure, false))
    }
}
