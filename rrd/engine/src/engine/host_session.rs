//! An AI client's sessions as records: what a host's hook stub reports, kept
//! as far as the operator's settings allow.
//!
//! A session is one `rrflow-host-session` record and each event one
//! `rrflow-host-event` record that names it. A submitted prompt whose text may
//! be kept becomes a prompt flight, so its context and what it read are
//! recorded by the path every prompt takes.

use super::*;
use rrd_contract::{
    ConfigurationSetting, HostEvent, HostEventAnswer, HostSessionRecording, LaunchPromptFlight,
    PromptFlightContextMode, PromptFlightContextRequest, PromptFlightProvider, SubmitHostEvent,
    DEFAULT_HOST_SESSION_CONTEXT_BYTES,
};
use rrflow_kv::{RuntimeReadBudget, RuntimeVersionedSource};
use std::collections::BTreeSet;

const SESSION: &str = "rrflow-host-session";
const EVENT: &str = "rrflow-host-event";
/// Attempts before a persistent cursor race is reported as a conflict.
const MAX_COMMIT_ATTEMPTS: u8 = 3;
/// Keys read to find the session and a replayed event.
const READ_KEYS: u64 = 4_096;

fn identity(domain: &str, parts: &[&str]) -> String {
    let mut bytes = domain.as_bytes().to_vec();
    for part in parts {
        bytes.push(0);
        bytes.extend_from_slice(part.as_bytes());
    }
    digest::sha256_hex(&bytes)[..40].to_owned()
}

fn register(registry: &mut RuntimeSchemaRegistry) -> Result<bool> {
    use RuntimeValueType::{Digest, String as Text, Unsigned};
    let required = RuntimePropertySchema::required;
    let optional = RuntimePropertySchema::optional;
    let table = |properties: Vec<(&str, RuntimePropertySchema)>| RuntimeRecordSchema {
        properties: properties
            .into_iter()
            .map(|(name, rule)| (name.to_owned(), rule))
            .collect(),
        allow_additional_properties: false,
        unique_properties: BTreeSet::new(),
    };
    let session = registry
        .define_record_table(
            RuntimeType::new(SESSION).map_err(core_contract)?,
            RuntimeLogicalModel::GraphNode,
            table(vec![
                ("host", required(Text)),
                ("host_session", required(Text)),
                ("started_at_unix_ms", required(Unsigned)),
            ]),
        )
        .map_err(core_contract)?;
    let event = registry
        .define_record_table(
            RuntimeType::new(EVENT).map_err(core_contract)?,
            RuntimeLogicalModel::GraphNode,
            table(vec![
                ("session", required(Text)),
                ("event", required(Text)),
                ("at_unix_ms", required(Unsigned)),
                ("recording", required(Text)),
                ("operation_sha256", required(Digest)),
                ("detail", optional(Text)),
                ("text_bytes", optional(Unsigned)),
                ("text_sha256", optional(Digest)),
                ("text", optional(Text)),
                ("flight_id", optional(Text)),
            ]),
        )
        .map_err(core_contract)?;
    Ok(session || event)
}

/// The fields of a record that say what it is, in the order they are shown.
const SHOWN_FIELDS: [&str; 7] = [
    "path",
    "name",
    "title",
    "predicate",
    "object",
    "body",
    "text",
];
/// The most of one field that is shown.
const SHOWN_FIELD_BYTES: usize = 480;

/// The context as text a client can add to a prompt: one line an item, whole
/// lines only, never more than `limit` bytes.
fn render_context(packet: &rrd_contract::ContextPacket, limit: u64) -> Option<String> {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut text = String::from("RRFlow context for this prompt, most relevant first:\n");
    let mut shown = 0;
    for item in &packet.items {
        // The record of a session is bookkeeping, never something a prompt is
        // answered with: it would feed each prompt its own trace.
        if [SESSION, EVENT]
            .iter()
            .any(|kind| item.identity.starts_with(&format!("record:{kind}:")))
        {
            continue;
        }
        let mut line = format!("- {}", item.identity);
        for field in SHOWN_FIELDS {
            if let Some(QueryValue::String(value)) = item.values.get(field) {
                let mut end = value.len().min(SHOWN_FIELD_BYTES);
                while !value.is_char_boundary(end) {
                    end -= 1;
                }
                let value = value[..end].replace(['\n', '\r'], " ");
                line.push_str(&format!(" | {field}: {value}"));
            }
        }
        line.push('\n');
        if text.len() + line.len() > limit {
            break;
        }
        text.push_str(&line);
        shown += 1;
    }
    (shown > 0).then_some(text)
}

impl RrdEngine {
    /// The context request a host session's prompt is answered with, inside
    /// what this installation allows a recall to read.
    fn host_context_request(
        &self,
        scope: &str,
        prompt: &str,
        now: u64,
    ) -> rrd_contract::AssembleContext {
        let recall = &self.engram_configuration.recall;
        rrd_contract::AssembleContext {
            scope: scope.to_owned(),
            query: prompt.trim().to_owned(),
            valid_at: now,
            seeds: Vec::new(),
            max_graph_depth: recall.max_graph_depth.min(1),
            max_items: recall.max_items.min(8),
            max_output_bytes: recall.max_output_bytes,
            max_storage_keys: recall.max_storage_keys,
        }
    }

    /// The record of one host event, if it was recorded.
    fn recorded_host_event(
        &self,
        scope: &ScopeId,
        event: &RuntimeRef,
    ) -> Result<Option<RuntimeRecord>> {
        let read = self.storage.runtime().read_stamp(scope)?;
        let registered = self
            .storage
            .runtime()
            .schema(scope)?
            .is_some_and(|schema| schema.records.keys().any(|kind| kind.as_str() == EVENT));
        if !registered {
            return Ok(None);
        }
        let source = RuntimeVersionedSource::Identity {
            model: RuntimeLogicalModel::GraphNode,
            reference: event.clone(),
        };
        Ok(self
            .storage
            .runtime()
            .read_versioned(&read, &[source], RuntimeReadBudget::new(READ_KEYS)?)?
            .changes
            .into_iter()
            .find_map(|change| match change.mutation {
                RuntimeMutation::Record { record } => Some(record),
                _ => None,
            }))
    }

    /// What the operator lets the engine keep of a host session, and how much
    /// context it may add to a prompt. With no preference stated: that an
    /// event happened, and the default budget.
    pub(in crate::engine) fn host_session_settings(&self) -> Result<(HostSessionRecording, u64)> {
        let values = self.effective_settings(&[
            ConfigurationSetting::HostSessionRecording,
            ConfigurationSetting::HostSessionContextBytes,
        ])?;
        let stated = |setting: ConfigurationSetting, default: u64| {
            values
                .get(&setting)
                .filter(|value| {
                    value.source != rrd_contract::ConfigurationValueSource::InstalledDefault
                })
                .map_or(default, |value| value.value)
        };
        Ok((
            HostSessionRecording::from_level(stated(
                ConfigurationSetting::HostSessionRecording,
                HostSessionRecording::Metadata.level(),
            )),
            stated(
                ConfigurationSetting::HostSessionContextBytes,
                DEFAULT_HOST_SESSION_CONTEXT_BYTES,
            ),
        ))
    }

    /// Records one event of a host session as far as the operator allows.
    pub fn submit_host_event(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &SubmitHostEvent,
        context: &RequestContext,
        now: u64,
    ) -> Result<HostEventAnswer> {
        let idempotency_key = context.idempotency_key.as_ref().ok_or_else(|| {
            ServiceError::Contract("a host event requires an idempotency key".into())
        })?;
        let (request_id, operation_id) =
            (context.request_id.as_str(), context.operation_id.as_str());
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let (_, _, authorization) = self.authorize_resource_without_data_policy(
            session_id,
            token,
            SecurityAction::HostEventSubmit,
            &self.instance_resource(),
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let (recording, context_bytes_allowed) = self.host_session_settings()?;
        // What the engine knows that bears on a prompt, whatever is recorded:
        // reading the prompt to answer it keeps nothing.
        let wanted = match &request.event {
            HostEvent::PromptSubmitted { prompt } if context_bytes_allowed > 0 => {
                Some(self.host_context_request(&request.scope, prompt, now))
            }
            _ => None,
        };
        let mut packet = None;
        let keep_text = recording == HostSessionRecording::Content;
        if let (Some(assemble), false) = (&wanted, keep_text) {
            packet = Some(self.assemble_context_at(assemble, authorization.as_ref())?);
        }
        if recording == HostSessionRecording::Off {
            return Ok(HostEventAnswer {
                recording,
                session: None,
                recorded_event: None,
                flight_id: None,
                context_bytes_allowed,
                additional_context: packet
                    .as_ref()
                    .and_then(|packet| render_context(packet, context_bytes_allowed)),
                idempotent_replay: false,
            });
        }

        let operation_sha256 = operation_digest(request)?;
        let session_key = identity(
            "rrd-host-session-v1",
            &[
                self.instance.as_str(),
                request.host.as_str(),
                request.host_session.as_str(),
            ],
        );
        let session =
            RuntimeRef::new(SESSION, format!("session-{session_key}")).map_err(core_contract)?;
        let event_key = identity(
            "rrd-host-event-v1",
            &[
                self.instance.as_str(),
                session_id.as_str(),
                idempotency_key.as_str(),
            ],
        );
        let event = RuntimeRef::new(EVENT, format!("event-{event_key}")).map_err(core_contract)?;
        // A retried hook is answered from what its first call recorded. It is
        // looked for before anything is launched: a retry arrives later, and a
        // flight launched again at the later time would not be the same flight.
        if let Some(record) = self.recorded_host_event(&scope, &event)? {
            if record.properties.get("operation_sha256")
                != Some(&RuntimeValue::Digest(operation_sha256.clone()))
            {
                return Err(ServiceError::IdempotencyConflict);
            }
            if let (None, Some(assemble)) = (&packet, &wanted) {
                packet = Some(self.assemble_context_at(assemble, authorization.as_ref())?);
            }
            return Ok(HostEventAnswer {
                recording,
                session: Some(vector::public_data_ref(&session)?),
                recorded_event: Some(vector::public_data_ref(&event)?),
                flight_id: match record.properties.get("flight_id") {
                    Some(RuntimeValue::String(flight)) => Some(
                        CanonicalId::new(flight.clone())
                            .map_err(|error| ServiceError::Contract(error.to_string()))?,
                    ),
                    _ => None,
                },
                context_bytes_allowed,
                additional_context: packet
                    .as_ref()
                    .and_then(|packet| render_context(packet, context_bytes_allowed)),
                idempotent_replay: true,
            });
        }

        // A prompt whose text may be kept takes the path every prompt takes,
        // and the context that flight was given is the context handed on.
        let flight_id = match &request.event {
            HostEvent::PromptSubmitted { prompt } if keep_text => {
                let context = wanted.as_ref().map_or(
                    PromptFlightContextRequest {
                        valid_at: now,
                        seeds: Vec::new(),
                        max_graph_depth: 0,
                        max_items: 1,
                        max_output_bytes: 1,
                        max_storage_keys: 1,
                    },
                    |assemble| PromptFlightContextRequest {
                        valid_at: assemble.valid_at,
                        seeds: Vec::new(),
                        max_graph_depth: assemble.max_graph_depth,
                        max_items: assemble.max_items,
                        max_output_bytes: assemble.max_output_bytes,
                        max_storage_keys: assemble.max_storage_keys,
                    },
                );
                let launched = self.launch_flight(
                    (session_id, token, idempotency_key),
                    &LaunchPromptFlight {
                        scope: request.scope.clone(),
                        prompt: prompt.clone(),
                        provider: PromptFlightProvider::Observe,
                        context_mode: if wanted.is_some() {
                            PromptFlightContextMode::Pruned
                        } else {
                            PromptFlightContextMode::Fresh
                        },
                        context,
                        acceptance_marker: None,
                        task_id: None,
                    },
                    now,
                    (request_id, operation_id),
                    &mut packet,
                )?;
                Some(launched.flight.record.flight_id)
            }
            _ => None,
        };
        let additional_context = packet
            .as_ref()
            .and_then(|packet| render_context(packet, context_bytes_allowed));
        let answer = |session, recorded_event, flight_id, idempotent_replay| HostEventAnswer {
            recording,
            session,
            recorded_event,
            flight_id,
            context_bytes_allowed,
            additional_context: additional_context.clone(),
            idempotent_replay,
        };

        // The writer slot is taken before the state is read, so nothing is
        // published between this read and this commit: a host event is never
        // lost to a writer that publishes continuously, as indexing does.
        let mut permit = self.admit_transaction(request, request_id, operation_id)?;
        for _ in 0..MAX_COMMIT_ATTEMPTS {
            let read = self.storage.runtime().read_stamp(&scope)?;
            let current_schema = self.storage.runtime().schema(&scope)?;
            if current_schema.as_ref().map(|schema| schema.revision) != read.schema_revision {
                continue;
            }
            let registered = current_schema
                .as_ref()
                .is_some_and(|schema| schema.records.keys().any(|kind| kind.as_str() == EVENT));
            let (mut known_session, mut replay) = (false, None);
            if registered {
                let sources =
                    [&session, &event].map(|reference| RuntimeVersionedSource::Identity {
                        model: RuntimeLogicalModel::GraphNode,
                        reference: reference.clone(),
                    });
                for change in self
                    .storage
                    .runtime()
                    .read_versioned(&read, &sources, RuntimeReadBudget::new(READ_KEYS)?)?
                    .changes
                {
                    if let RuntimeMutation::Record { record } = change.mutation {
                        if record.reference == session {
                            known_session = true;
                        } else if record.reference == event {
                            replay = Some(record);
                        }
                    }
                }
            }
            if let Some(record) = replay {
                let same = record.properties.get("operation_sha256")
                    == Some(&RuntimeValue::Digest(operation_sha256.clone()));
                if !same {
                    return Err(ServiceError::IdempotencyConflict);
                }
                return Ok(answer(
                    Some(vector::public_data_ref(&session)?),
                    Some(vector::public_data_ref(&event)?),
                    flight_id,
                    true,
                ));
            }

            let mut mutations = Vec::with_capacity(3);
            let mut registry = current_schema
                .clone()
                .unwrap_or_else(|| RuntimeSchemaRegistry::empty(1, "install host session tables"));
            if register(&mut registry)? {
                if let Some(current) = &current_schema {
                    registry.revision = current.revision.checked_add(1).ok_or_else(|| {
                        ServiceError::Contract("runtime schema revision overflowed".into())
                    })?;
                    registry.migration = "install host session tables".into();
                }
                mutations.push(RuntimeMutation::Schema { registry });
            }
            if !known_session {
                mutations.push(RuntimeMutation::Record {
                    record: RuntimeRecord {
                        reference: session.clone(),
                        valid_from: now,
                        valid_to: None,
                        properties: RuntimeProperties::from([
                            (
                                "host".into(),
                                RuntimeValue::String(request.host.as_str().into()),
                            ),
                            (
                                "host_session".into(),
                                RuntimeValue::String(request.host_session.as_str().into()),
                            ),
                            ("started_at_unix_ms".into(), RuntimeValue::Unsigned(now)),
                        ]),
                    },
                });
            }
            let mut properties = RuntimeProperties::from([
                (
                    "session".into(),
                    RuntimeValue::String(session.id.as_str().into()),
                ),
                (
                    "event".into(),
                    RuntimeValue::String(request.event.name().into()),
                ),
                ("at_unix_ms".into(), RuntimeValue::Unsigned(now)),
                (
                    "recording".into(),
                    RuntimeValue::String(if keep_text { "content" } else { "metadata" }.into()),
                ),
                (
                    "operation_sha256".into(),
                    RuntimeValue::Digest(operation_sha256.clone()),
                ),
            ]);
            let detail = match &request.event {
                HostEvent::SessionStarted { source } => Some(format!("{source:?}").to_lowercase()),
                HostEvent::ToolUsed { tool, outcome } => {
                    Some(format!("{tool} {}", format!("{outcome:?}").to_lowercase()))
                }
                HostEvent::CompactionRequested { trigger } => {
                    Some(format!("{trigger:?}").to_lowercase())
                }
                HostEvent::SessionEnded { reason } => Some(reason.clone()),
                HostEvent::PromptSubmitted { .. } | HostEvent::TurnEnded { .. } => None,
            };
            if let Some(detail) = detail {
                properties.insert("detail".into(), RuntimeValue::String(detail));
            }
            if let Some(text) = request.event.content() {
                properties.insert(
                    "text_bytes".into(),
                    RuntimeValue::Unsigned(text.len() as u64),
                );
                properties.insert(
                    "text_sha256".into(),
                    RuntimeValue::Digest(digest::sha256_hex(text.as_bytes())),
                );
                if keep_text {
                    properties.insert("text".into(), RuntimeValue::String(text.to_owned()));
                }
            }
            if let Some(flight_id) = &flight_id {
                properties.insert(
                    "flight_id".into(),
                    RuntimeValue::String(flight_id.as_str().into()),
                );
            }
            mutations.push(RuntimeMutation::Record {
                record: RuntimeRecord {
                    reference: event.clone(),
                    valid_from: now,
                    valid_to: None,
                    properties,
                },
            });
            let commit = RuntimeCommit {
                scope: scope.clone(),
                at: now,
                actor: format!("session:{}", session_id.as_str()),
                expected_cursor: read.commit_cursor,
                mutations,
            };
            commit.validate().map_err(core_contract)?;
            permit.charge(
                &commit,
                self.engram_configuration
                    .storage
                    .transaction_admission_bytes,
            )?;
            match self.storage.runtime().commit(&commit) {
                Ok(_) => {
                    return Ok(answer(
                        Some(vector::public_data_ref(&session)?),
                        Some(vector::public_data_ref(&event)?),
                        flight_id,
                        false,
                    ))
                }
                Err(rrflow_kv::Error::RuntimeConflict { .. }) => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(ServiceError::StorageConflict(format!(
            "the host event lost the runtime cursor race in all {MAX_COMMIT_ATTEMPTS} attempts"
        )))
    }
}
