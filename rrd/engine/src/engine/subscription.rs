use super::*;

const SUBSCRIPTION_STATE_FORMAT: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SubscriptionState {
    format_version: u16,
    subscription_id: CorrelationId,
    owner_session_id: CorrelationId,
    open_idempotency_key: CorrelationId,
    open_operation_sha256: String,
    stream: SubscriptionStream,
    stream_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result_identity_version: Option<u16>,
    acknowledged_cursor: u64,
    batch_size: u64,
    max_in_flight: u16,
    retention_cursor_window: u64,
    lease_ms: u64,
    heartbeat_interval_ms: u64,
    connection_generation: u64,
    lease_expires_at_unix_ms: u64,
    next_delivery_sequence: u64,
    pending: Vec<PendingDelivery>,
    status: SubscriptionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closure: Option<SubscriptionClosure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PendingDelivery {
    connection_generation: u64,
    delivery_sequence: u64,
    from_cursor: u64,
    through_cursor: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SubscriptionClosure {
    idempotency_key: CorrelationId,
    operation_sha256: String,
    closed_at_unix_ms: u64,
}

impl RrdEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn open_subscription(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        idempotency_key: &CorrelationId,
        request: &OpenSubscription,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<OpenSubscriptionResult> {
        request
            .validate()
            .map_err(|error| ServiceError::Subscription(error.to_string()))?;
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SubscriptionOpen,
            now,
            request_id,
            operation_id,
        )?;
        self.authorize_stream(&session, &request.stream, now)?;
        ensure_subscription_scope(self, &request.stream)?;

        let result_identity_version = match &request.stream {
            SubscriptionStream::Changefeed { .. } => None,
            SubscriptionStream::LiveQuery {
                result_identity_version,
                ..
            } => {
                let current = rrflow_core::result_identity::RESULT_IDENTITY_VERSION;
                if result_identity_version.is_some_and(|version| version != current)
                    || (request.after_cursor > 0 && *result_identity_version != Some(current))
                {
                    return Err(ServiceError::Subscription(
                        "live subscription continuation requires the current result identity version; establish a new baseline".into(),
                    ));
                }
                Some(current)
            }
        };

        let head = self.storage.runtime().cursor()?;
        validate_resume_cursor(request.after_cursor, head, request.retention_cursor_window)?;
        let operation_sha256 = operation_digest(request)?;
        let key = subscription_key(&self.instance, &request.subscription_id);
        if let Some(bytes) = self.storage.control().get(&key)? {
            let state = decode_subscription(&bytes)?;
            ensure_owner(&state, session_id)?;
            if state.open_idempotency_key != *idempotency_key
                || state.open_operation_sha256 != operation_sha256
            {
                return Err(ServiceError::IdempotencyConflict);
            }
            return Ok(OpenSubscriptionResult {
                subscription: subscription_snapshot(&state, head),
                idempotent_replay: true,
            });
        }

        let stream_sha256 = operation_digest(&request.stream)?;
        let state = SubscriptionState {
            format_version: SUBSCRIPTION_STATE_FORMAT,
            subscription_id: request.subscription_id.clone(),
            owner_session_id: session_id.clone(),
            open_idempotency_key: idempotency_key.clone(),
            open_operation_sha256: operation_sha256,
            stream: request.stream.clone(),
            stream_sha256,
            result_identity_version,
            acknowledged_cursor: request.after_cursor,
            batch_size: request.batch_size,
            max_in_flight: request.max_in_flight,
            retention_cursor_window: request.retention_cursor_window,
            lease_ms: request.lease_ms,
            heartbeat_interval_ms: request.heartbeat_interval_ms,
            connection_generation: 0,
            lease_expires_at_unix_ms: now.saturating_add(request.lease_ms),
            next_delivery_sequence: 1,
            pending: Vec::new(),
            status: SubscriptionStatus::Open,
            closure: None,
        };
        replace_subscription(
            self,
            key,
            None,
            &state,
            now,
            session_id,
            "subscription.opened",
            request_id,
            operation_id,
        )?;
        Ok(OpenSubscriptionResult {
            subscription: subscription_snapshot(&state, head),
            idempotent_replay: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn connect_subscription(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        resume: &SubscriptionResume,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SubscriptionSnapshot> {
        resume
            .validate()
            .map_err(|error| ServiceError::Subscription(error.to_string()))?;
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SubscriptionConnect,
            now,
            request_id,
            operation_id,
        )?;
        let key = subscription_key(&self.instance, &resume.subscription_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SubscriptionNotFound)?;
        let mut state = decode_subscription(&bytes)?;
        ensure_owner(&state, session_id)?;
        ensure_subscription_open(&state, now)?;
        ensure_live_identity_current(&state)?;
        if state.stream_sha256 != resume.stream_sha256
            || state.connection_generation != resume.connection_generation
            || state.acknowledged_cursor != resume.acknowledged_cursor
        {
            return Err(ServiceError::Subscription(
                "subscription resume coordinates do not match durable state".into(),
            ));
        }
        self.authorize_stream(&session, &state.stream, now)?;
        let head = self.storage.runtime().cursor()?;
        validate_resume_cursor(
            state.acknowledged_cursor,
            head,
            state.retention_cursor_window,
        )?;
        state.connection_generation = state
            .connection_generation
            .checked_add(1)
            .ok_or_else(|| ServiceError::Subscription("connection generation overflow".into()))?;
        state.lease_expires_at_unix_ms = now.saturating_add(state.lease_ms);
        // An interrupted connection never advances the durable ACK. Clear its
        // outstanding window so the replacement connection replays exactly.
        state.pending.clear();
        replace_subscription(
            self,
            key,
            Some(bytes),
            &state,
            now,
            session_id,
            "subscription.connected",
            request_id,
            operation_id,
        )?;
        Ok(subscription_snapshot(&state, head))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn next_subscription_delivery(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        subscription_id: &CorrelationId,
        connection_generation: u64,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SubscriptionPoll> {
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SubscriptionConnect,
            now,
            request_id,
            operation_id,
        )?;
        let key = subscription_key(&self.instance, subscription_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SubscriptionNotFound)?;
        let mut state = decode_subscription(&bytes)?;
        ensure_owner(&state, session_id)?;
        ensure_subscription_open(&state, now)?;
        ensure_live_identity_current(&state)?;
        ensure_generation(&state, connection_generation)?;
        let data_policy = self.authorize_stream(&session, &state.stream, now)?;
        let head = self.storage.runtime().cursor()?;
        validate_resume_cursor(
            state.acknowledged_cursor,
            head,
            state.retention_cursor_window,
        )?;
        if state.pending.len() >= usize::from(state.max_in_flight) {
            return Err(ServiceError::SubscriptionBackpressure);
        }
        let after_cursor = state
            .pending
            .last()
            .map(|delivery| delivery.through_cursor)
            .unwrap_or(state.acknowledged_cursor);
        if after_cursor >= head {
            return Ok(SubscriptionPoll::Idle {
                subscription: subscription_snapshot(&state, head),
            });
        }

        let delivery_sequence = state.next_delivery_sequence;
        state.next_delivery_sequence = state
            .next_delivery_sequence
            .checked_add(1)
            .ok_or_else(|| ServiceError::Subscription("delivery sequence overflow".into()))?;
        let (through_cursor, delivery) = match &state.stream {
            SubscriptionStream::Changefeed { scope } => {
                let page = self.read_changefeed_page(&ReadChangefeed {
                    scope: scope.clone(),
                    after_cursor,
                    limit: state.batch_size,
                })?;
                let through = page.through_cursor;
                (through, SubscriptionDelivery::Changefeed { page })
            }
            SubscriptionStream::LiveQuery {
                scope,
                query,
                parameters,
                budget,
                max_delta_rows,
                ..
            } => {
                let delta = self.poll_live_query_page(
                    &PollLiveQuery {
                        scope: scope.clone(),
                        query: query.clone(),
                        parameters: parameters.clone(),
                        after_cursor,
                        result_identity_version: state.result_identity_version,
                        budget: budget.clone(),
                        max_delta_rows: *max_delta_rows,
                        wait_timeout_ms: 0,
                    },
                    data_policy.as_ref(),
                )?;
                let through = delta.through_cursor;
                (through, SubscriptionDelivery::LiveQuery { delta })
            }
        };
        if through_cursor <= after_cursor {
            return Ok(SubscriptionPoll::Idle {
                subscription: subscription_snapshot(&state, head),
            });
        }
        state.pending.push(PendingDelivery {
            connection_generation,
            delivery_sequence,
            from_cursor: after_cursor,
            through_cursor,
        });
        replace_subscription(
            self,
            key,
            Some(bytes),
            &state,
            now,
            session_id,
            "subscription.delivery-recorded",
            request_id,
            operation_id,
        )?;
        Ok(SubscriptionPoll::Delivery {
            batch: SubscriptionDeliveryBatch {
                subscription_id: state.subscription_id,
                connection_generation,
                delivery_sequence,
                from_cursor: after_cursor,
                through_cursor,
                delivery,
            },
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn acknowledge_subscription(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        acknowledgement: &SubscriptionAcknowledgement,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SubscriptionSnapshot> {
        acknowledgement
            .validate()
            .map_err(|error| ServiceError::Subscription(error.to_string()))?;
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SubscriptionAck,
            now,
            request_id,
            operation_id,
        )?;
        let key = subscription_key(&self.instance, &acknowledgement.subscription_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SubscriptionNotFound)?;
        let mut state = decode_subscription(&bytes)?;
        ensure_owner(&state, session_id)?;
        ensure_subscription_open(&state, now)?;
        ensure_live_identity_current(&state)?;
        self.authorize_stream(&session, &state.stream, now)?;
        ensure_generation(&state, acknowledgement.connection_generation)?;
        let position = state.pending.iter().position(|delivery| {
            delivery.connection_generation == acknowledgement.connection_generation
                && delivery.delivery_sequence == acknowledgement.delivery_sequence
                && delivery.through_cursor == acknowledgement.through_cursor
        });
        let position = position.ok_or_else(|| {
            ServiceError::Subscription(
                "ACK does not identify an outstanding delivery in this connection".into(),
            )
        })?;
        state.acknowledged_cursor = acknowledgement.through_cursor;
        state.pending.drain(..=position);
        state.lease_expires_at_unix_ms = now.saturating_add(state.lease_ms);
        let head = self.storage.runtime().cursor()?;
        replace_subscription(
            self,
            key,
            Some(bytes),
            &state,
            now,
            session_id,
            "subscription.acknowledged",
            request_id,
            operation_id,
        )?;
        Ok(subscription_snapshot(&state, head))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn renew_subscription_lease(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        coordinate: &SubscriptionLeaseCoordinate,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SubscriptionSnapshot> {
        coordinate
            .validate()
            .map_err(|error| ServiceError::Subscription(error.to_string()))?;
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SubscriptionAck,
            now,
            request_id,
            operation_id,
        )?;
        let key = subscription_key(&self.instance, &coordinate.subscription_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SubscriptionNotFound)?;
        let mut state = decode_subscription(&bytes)?;
        ensure_owner(&state, session_id)?;
        ensure_subscription_open(&state, now)?;
        ensure_live_identity_current(&state)?;
        self.authorize_stream(&session, &state.stream, now)?;
        ensure_generation(&state, coordinate.connection_generation)?;
        if state.acknowledged_cursor != coordinate.acknowledged_cursor {
            return Err(ServiceError::Subscription(
                "subscription heartbeat cursor does not match durable ACK".into(),
            ));
        }
        state.lease_expires_at_unix_ms = now.saturating_add(state.lease_ms);
        let head = self.storage.runtime().cursor()?;
        replace_subscription(
            self,
            key,
            Some(bytes),
            &state,
            now,
            session_id,
            "subscription.lease-renewed",
            request_id,
            operation_id,
        )?;
        Ok(subscription_snapshot(&state, head))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn close_subscription(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        idempotency_key: &CorrelationId,
        request: &CloseSubscription,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<CloseSubscriptionResult> {
        let _ = self.authorize(
            session_id,
            token,
            SecurityAction::SubscriptionClose,
            now,
            request_id,
            operation_id,
        )?;
        let key = subscription_key(&self.instance, &request.subscription_id);
        let bytes = self
            .storage
            .control()
            .get(&key)?
            .ok_or(ServiceError::SubscriptionNotFound)?;
        let mut state = decode_subscription(&bytes)?;
        ensure_owner(&state, session_id)?;
        let digest = operation_digest(request)?;
        if let Some(closure) = &state.closure {
            if closure.idempotency_key != *idempotency_key || closure.operation_sha256 != digest {
                return Err(ServiceError::IdempotencyConflict);
            }
            return Ok(CloseSubscriptionResult {
                subscription: subscription_snapshot(&state, self.storage.runtime().cursor()?),
                idempotent_replay: true,
            });
        }
        state.status = SubscriptionStatus::Closed;
        state.pending.clear();
        state.closure = Some(SubscriptionClosure {
            idempotency_key: idempotency_key.clone(),
            operation_sha256: digest,
            closed_at_unix_ms: now,
        });
        let head = self.storage.runtime().cursor()?;
        replace_subscription(
            self,
            key,
            Some(bytes),
            &state,
            now,
            session_id,
            "subscription.closed",
            request_id,
            operation_id,
        )?;
        Ok(CloseSubscriptionResult {
            subscription: subscription_snapshot(&state, head),
            idempotent_replay: false,
        })
    }
}

impl RrdEngine {
    /// Authorizes a stream for the session. A changefeed cannot withhold rows
    /// or fields, so a grant with a data policy refuses it. A live query takes
    /// the policy as a one-shot query does; the query is checked against it
    /// here so a filter or sort key on a hidden field fails at once.
    fn authorize_stream(
        &self,
        session: &SessionState,
        stream: &SubscriptionStream,
        now: u64,
    ) -> Result<Option<rrflow_security::DataPolicy>> {
        let SubscriptionStream::LiveQuery { query, .. } = stream else {
            self.authorize_session_policy(session, stream_action(stream), now)?;
            return Ok(None);
        };
        let policy = self.session_data_policy(session, SecurityAction::QueryLivePoll, now)?;
        if let Some(policy) = &policy {
            let mut parsed =
                rrflow_ql::parse(query).map_err(|error| ServiceError::Query(error.to_string()))?;
            super::query::apply_query_policy(&mut parsed, policy)?;
        }
        Ok(policy)
    }
}

fn stream_action(stream: &SubscriptionStream) -> SecurityAction {
    match stream {
        SubscriptionStream::Changefeed { .. } => SecurityAction::ChangefeedFollow,
        SubscriptionStream::LiveQuery { .. } => SecurityAction::QueryLivePoll,
    }
}

fn ensure_subscription_scope(engine: &RrdEngine, stream: &SubscriptionStream) -> Result<()> {
    let scope = match stream {
        SubscriptionStream::Changefeed { scope } | SubscriptionStream::LiveQuery { scope, .. } => {
            scope
        }
    };
    if scope != &format!("instance:{}", engine.instance) {
        return Err(ServiceError::WrongScope);
    }
    Ok(())
}

fn validate_resume_cursor(after: u64, head: u64, retention_window: u64) -> Result<()> {
    if after > head {
        return Err(ServiceError::Subscription(format!(
            "subscription resume cursor {after} exceeds runtime head {head}"
        )));
    }
    let floor = head.saturating_sub(retention_window);
    if after < floor {
        return Err(ServiceError::SubscriptionExpired {
            requested: after,
            retention_floor: floor,
            head,
        });
    }
    Ok(())
}

fn subscription_key(instance: &CanonicalId, subscription_id: &CorrelationId) -> String {
    format!(
        "server/state/{}/subscription/{}",
        instance.as_str(),
        subscription_id.as_str()
    )
}

fn decode_subscription(bytes: &[u8]) -> Result<SubscriptionState> {
    let state: SubscriptionState = serde_json::from_slice(bytes).map_err(contract_json)?;
    if state.format_version != SUBSCRIPTION_STATE_FORMAT {
        return Err(ServiceError::Subscription(format!(
            "unsupported subscription-state format {}",
            state.format_version
        )));
    }
    if state.pending.len() > usize::from(state.max_in_flight)
        || state.pending.windows(2).any(|pair| {
            pair[0].delivery_sequence >= pair[1].delivery_sequence
                || pair[0].through_cursor != pair[1].from_cursor
        })
    {
        return Err(ServiceError::Subscription(
            "durable subscription delivery window is invalid".into(),
        ));
    }
    Ok(state)
}

fn ensure_owner(state: &SubscriptionState, session_id: &CorrelationId) -> Result<()> {
    if state.owner_session_id != *session_id {
        return Err(ServiceError::PermissionDenied);
    }
    Ok(())
}

fn ensure_subscription_open(state: &SubscriptionState, now: u64) -> Result<()> {
    if state.status != SubscriptionStatus::Open {
        return Err(ServiceError::SubscriptionClosed);
    }
    if now >= state.lease_expires_at_unix_ms {
        return Err(ServiceError::SubscriptionLeaseExpired);
    }
    Ok(())
}

fn ensure_live_identity_current(state: &SubscriptionState) -> Result<()> {
    if matches!(&state.stream, SubscriptionStream::LiveQuery { .. })
        && state.result_identity_version
            != Some(rrflow_core::result_identity::RESULT_IDENTITY_VERSION)
    {
        return Err(ServiceError::Subscription(
            "live subscription uses an obsolete result identity version; close it and establish a new baseline".into(),
        ));
    }
    Ok(())
}

fn ensure_generation(state: &SubscriptionState, generation: u64) -> Result<()> {
    if generation == 0 || generation != state.connection_generation {
        return Err(ServiceError::SubscriptionConnectionReplaced);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn replace_subscription(
    engine: &RrdEngine,
    key: String,
    expected: Option<Vec<u8>>,
    state: &SubscriptionState,
    now: u64,
    session_id: &CorrelationId,
    action: &str,
    request_id: &str,
    operation_id: &str,
) -> Result<()> {
    commit_engine_control(
        &engine.storage,
        key,
        expected,
        state,
        EngineControlContext {
            now,
            session_id,
            action,
            request_id,
            operation_id,
        },
    )
}

fn subscription_snapshot(state: &SubscriptionState, head: u64) -> SubscriptionSnapshot {
    SubscriptionSnapshot {
        subscription_id: state.subscription_id.clone(),
        stream_sha256: state.stream_sha256.clone(),
        acknowledged_cursor: state.acknowledged_cursor,
        result_identity_version: state.result_identity_version,
        retention_floor_cursor: head.saturating_sub(state.retention_cursor_window),
        head_cursor: head,
        batch_size: state.batch_size,
        max_in_flight: state.max_in_flight,
        connection_generation: state.connection_generation,
        lease_expires_at_unix_ms: state.lease_expires_at_unix_ms,
        heartbeat_interval_ms: state.heartbeat_interval_ms,
        status: state.status,
    }
}
