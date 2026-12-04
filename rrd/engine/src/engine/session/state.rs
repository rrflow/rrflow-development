//! A session's stored state: loading and expiring it, its lease and token,
//! and where it is kept.

use super::*;

impl RrdEngine {
    pub(in crate::engine) fn load_authenticated(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
    ) -> Result<(Vec<u8>, SessionState)> {
        let bytes = self
            .storage
            .control()
            .get(&session_key(&self.instance, session_id))?
            .ok_or(ServiceError::SessionNotFound)?;
        let state = decode_session(&bytes)?;
        if state.token_sha256 != digest::sha256_hex(token.as_str().as_bytes()) {
            return Err(ServiceError::Unauthenticated);
        }
        Ok((bytes, state))
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn require_active_or_expire(
        &self,
        session_id: &CorrelationId,
        expected: Vec<u8>,
        state: &mut SessionState,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<()> {
        if state.status != SessionStatus::Active {
            return Err(ServiceError::SessionExpired);
        }
        if now < state.idle_expires_at_unix_ms && now < state.absolute_expires_at_unix_ms {
            return Ok(());
        }
        state.status = SessionStatus::Expired;
        for transaction in state.transactions.values_mut() {
            if transaction.lease.state == TransactionState::Open
                && transaction.commit_intent.is_none()
            {
                transaction.lease.state = TransactionState::Expired;
            }
        }
        self.replace_session(
            session_id,
            expected,
            state,
            now,
            "session.expired",
            request_id,
            operation_id,
        )?;
        Err(ServiceError::SessionExpired)
    }

    pub(in crate::engine) fn replay_created_session(
        &self,
        state: SessionState,
        idempotency_key: &CorrelationId,
        operation_sha256: &str,
    ) -> Result<SessionLease> {
        if state.creation_idempotency_key != *idempotency_key
            || state.creation_operation_sha256 != operation_sha256
        {
            return Err(ServiceError::IdempotencyConflict);
        }
        self.session_lease(&state, 0, state.creation_idle_expires_at_unix_ms)
    }

    pub(in crate::engine) fn session_lease(
        &self,
        state: &SessionState,
        token_generation: u64,
        idle_expires_at_unix_ms: u64,
    ) -> Result<SessionLease> {
        let token = self.session_token(&state.session_id, token_generation)?;
        Ok(lease_from_state(state, token, idle_expires_at_unix_ms))
    }

    pub(in crate::engine) fn session_token(
        &self,
        session_id: &CorrelationId,
        token_generation: u64,
    ) -> Result<CorrelationId> {
        self.keyed_id(
            "token",
            &[session_id.as_str(), &token_generation.to_string()],
        )
    }

    pub(in crate::engine) fn keyed_id(
        &self,
        prefix: &str,
        parts: &[&str],
    ) -> Result<CorrelationId> {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.token_key)
            .expect("HMAC accepts a 32-byte key");
        mac.update(prefix.as_bytes());
        mac.update(b"\0");
        mac.update(self.instance.as_str().as_bytes());
        for part in parts {
            mac.update(b"\0");
            mac.update(part.as_bytes());
        }
        let bytes = mac.finalize().into_bytes();
        CorrelationId::new(format!("{prefix}-{}", lower_hex(bytes.as_slice())))
            .map_err(|error| ServiceError::Contract(error.to_string()))
    }
}

pub(in crate::engine) fn touch_session(state: &mut SessionState, now: u64) {
    state.idle_expires_at_unix_ms = now
        .saturating_add(state.limits.idle_timeout_ms)
        .min(state.absolute_expires_at_unix_ms);
}

pub(in crate::engine) fn decode_session(bytes: &[u8]) -> Result<SessionState> {
    let state: SessionState = serde_json::from_slice(bytes).map_err(contract_json)?;
    if state.format_version != SESSION_STATE_FORMAT {
        return Err(ServiceError::Contract(format!(
            "unsupported session-state format {}; expected {SESSION_STATE_FORMAT}",
            state.format_version
        )));
    }
    if state.terminal_transaction_format != session_transactions::terminal_transaction_format() {
        return Err(ServiceError::Contract(
            "unsupported session terminal-transaction format".into(),
        ));
    }
    Ok(state)
}

pub(in crate::engine) fn lease_from_state(
    state: &SessionState,
    token: CorrelationId,
    idle_expires_at_unix_ms: u64,
) -> SessionLease {
    SessionLease {
        session_id: state.session_id.clone(),
        token,
        issued_at_unix_ms: state.issued_at_unix_ms,
        idle_expires_at_unix_ms,
        absolute_expires_at_unix_ms: state.absolute_expires_at_unix_ms,
        limits: state.limits.clone(),
    }
}

pub(in crate::engine) fn termination(
    session_id: CorrelationId,
    closure: &ClosureRecord,
    idempotent_replay: bool,
) -> SessionTermination {
    SessionTermination {
        session_id,
        state: SessionEndState::Closed,
        ended_at_unix_ms: closure.ended_at_unix_ms,
        affected_open_transactions: closure.affected_open_transactions,
        idempotent_replay,
    }
}

pub(in crate::engine) fn lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[usize::from(byte >> 4)] as char);
        output.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    output
}

pub(in crate::engine) fn session_key(instance: &CanonicalId, session: &CorrelationId) -> String {
    format!("server/state/{instance}/session/{}", session.as_str())
}
