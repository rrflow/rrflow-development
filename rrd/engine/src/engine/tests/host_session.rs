use super::*;
use rrd_contract::{
    ApplyProjectConfiguration, ConfigurationChange, ConfigurationSetting, HostEvent,
    HostSessionRecording, HostSessionSource, InstalledEngramIdentity, NumericConfiguration,
    PreviewProjectConfiguration, SessionLease, SubmitHostEvent, HOST_EVENT_VERSION,
};
use std::collections::BTreeMap;

const INSTANCE_SCOPE: &str = "instance:test-instance";

fn event(event: HostEvent) -> SubmitHostEvent {
    SubmitHostEvent {
        contract_version: HOST_EVENT_VERSION,
        scope: INSTANCE_SCOPE.into(),
        host: CanonicalId::new("claude-code").unwrap(),
        host_session: id("8f2c1d9e-host-session"),
        event,
    }
}

fn lease(engine: &RrdEngine) -> SessionLease {
    engine
        .create_session(
            &session_request(5_000, 4),
            &id("host-session"),
            1_000,
            "s",
            "s",
        )
        .unwrap()
}

fn submit(
    engine: &RrdEngine,
    lease: &SessionLease,
    key: &str,
    request: &SubmitHostEvent,
    now: u64,
) -> crate::Result<rrd_contract::HostEventAnswer> {
    engine.submit_host_event(
        &lease.session_id,
        &lease.token,
        request,
        &mutation_context(&id(key), key, key),
        now,
    )
}

fn rows(engine: &RrdEngine, kind: &str) -> Vec<BTreeMap<String, rrflow_core::RuntimeValue>> {
    use rrflow_core::{RuntimeMutation, RuntimeType, ScopeId};
    use rrflow_kv::{Repositories, RuntimeReadBudget, RuntimeVersionedSource};
    let scope = ScopeId::new(INSTANCE_SCOPE).unwrap();
    let read = engine.storage.runtime().read_stamp(&scope).unwrap();
    engine
        .storage
        .runtime()
        .read_versioned(
            &read,
            &[RuntimeVersionedSource::Records {
                kind: Some(RuntimeType::new(kind).unwrap()),
            }],
            RuntimeReadBudget::new(10_000).unwrap(),
        )
        .unwrap()
        .changes
        .into_iter()
        .filter_map(|change| match change.mutation {
            RuntimeMutation::Record { record } => Some(record.properties),
            _ => None,
        })
        .collect()
}

/// With no preference stated, a session leaves a trace of what happened and
/// none of what was said: the prompt's size and digest, not its text, and no
/// prompt flight.
#[test]
fn a_host_session_is_kept_as_metadata_until_the_operator_says_otherwise() {
    use rrflow_core::RuntimeValue;
    let (_root, engine) = isolated_engine();
    let lease = lease(&engine);
    let started = submit(
        &engine,
        &lease,
        "host-start",
        &event(HostEvent::SessionStarted {
            source: HostSessionSource::Startup,
        }),
        1_100,
    )
    .unwrap();
    assert_eq!(started.recording, HostSessionRecording::Metadata);
    assert!(started.session.is_some() && started.recorded_event.is_some());
    assert_eq!(started.context_bytes_allowed, 4_096);

    let prompt = event(HostEvent::PromptSubmitted {
        prompt: "where is the follower's lease renewed".into(),
    });
    let answered = submit(&engine, &lease, "host-prompt", &prompt, 1_200).unwrap();
    assert_eq!(answered.session, started.session, "one session, two events");
    assert_eq!(answered.flight_id, None);
    assert!(!answered.idempotent_replay);

    assert_eq!(rows(&engine, "rrflow-host-session").len(), 1);
    let events = rows(&engine, "rrflow-host-event");
    assert_eq!(events.len(), 2);
    let kept = events
        .iter()
        .find(|row| row.get("event") == Some(&RuntimeValue::String("prompt_submitted".into())))
        .unwrap();
    assert_eq!(kept.get("text_bytes"), Some(&RuntimeValue::Unsigned(37)));
    assert!(kept.contains_key("text_sha256"));
    assert!(
        !kept.contains_key("text"),
        "the prompt's text was kept: {kept:?}"
    );

    // The hook is retried: the same answer, and nothing written twice.
    let replay = submit(&engine, &lease, "host-prompt", &prompt, 1_300).unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.recorded_event, answered.recorded_event);
    assert_eq!(rows(&engine, "rrflow-host-event").len(), 2);
    // The same key for another event is refused.
    let other = event(HostEvent::PromptSubmitted {
        prompt: "another prompt".into(),
    });
    assert!(matches!(
        submit(&engine, &lease, "host-prompt", &other, 1_400),
        Err(ServiceError::IdempotencyConflict)
    ));
}

fn prefer(engine: &RrdEngine, lease: &SessionLease, revision: u64, level: u64, key: &str) {
    let plan = engine
        .preview_project_configuration(
            &lease.session_id,
            &lease.token,
            &PreviewProjectConfiguration {
                expected_revision: revision,
                change: ConfigurationChange {
                    valid_from_unix_ms: 0,
                    valid_to_unix_ms: None,
                    settings: BTreeMap::from([(
                        ConfigurationSetting::HostSessionRecording,
                        NumericConfiguration {
                            minimum: None,
                            maximum: None,
                            preference: Some(level),
                        },
                    )]),
                },
            },
            &mutation_context(&id(&format!("{key}-preview")), key, key),
            1_001,
        )
        .unwrap();
    engine
        .apply_project_configuration(
            &lease.session_id,
            &lease.token,
            &ApplyProjectConfiguration {
                approved_plan_sha256: plan.plan_sha256.clone(),
                plan,
            },
            &mutation_context(&id(&format!("{key}-apply")), key, key),
            1_002,
        )
        .unwrap();
}

/// The operator chooses: with content on, the prompt's text is kept and the
/// prompt is a flight; with recording off, nothing is written at all.
#[test]
fn the_operators_setting_decides_what_a_host_session_keeps() {
    use rrflow_core::RuntimeValue;
    use rrflow_kv::Repositories;
    let (_root, mut engine) = isolated_engine();
    engine.installed_engram = Some(InstalledEngramIdentity {
        project_id: CanonicalId::new("host-project").unwrap(),
        engram_id: CanonicalId::new("host-engram").unwrap(),
        instance_id: instance(),
    });
    let lease = lease(&engine);
    prefer(
        &engine,
        &lease,
        0,
        HostSessionRecording::Content.level(),
        "host-content",
    );
    let prompt = event(HostEvent::PromptSubmitted {
        prompt: "keep this prompt".into(),
    });
    let answered = submit(&engine, &lease, "host-kept", &prompt, 1_500).unwrap();
    assert_eq!(answered.recording, HostSessionRecording::Content);
    assert!(
        answered.flight_id.is_some(),
        "a kept prompt is a prompt flight"
    );
    let events = rows(&engine, "rrflow-host-event");
    assert_eq!(
        events[0].get("text"),
        Some(&RuntimeValue::String("keep this prompt".into()))
    );

    prefer(
        &engine,
        &lease,
        1,
        HostSessionRecording::Off.level(),
        "host-off",
    );
    let before = engine.storage.runtime().cursor().unwrap();
    let silent = submit(
        &engine,
        &lease,
        "host-silent",
        &event(HostEvent::TurnEnded {
            last_message: Some("nothing of this is kept".into()),
        }),
        1_600,
    )
    .unwrap();
    assert_eq!(silent.recording, HostSessionRecording::Off);
    assert!(silent.session.is_none() && silent.recorded_event.is_none());
    assert_eq!(engine.storage.runtime().cursor().unwrap(), before);
}

/// A prompt is answered with what the engine knows that bears on it, inside
/// the operator's budget. Reading the prompt to answer it keeps none of it:
/// under the default the text is still not recorded. With content on, the
/// context handed back is the context the prompt's flight was given.
#[test]
fn a_prompt_is_answered_with_context_inside_the_operators_budget() {
    let (_root, mut engine) = isolated_engine();
    engine.installed_engram = Some(InstalledEngramIdentity {
        project_id: CanonicalId::new("host-project").unwrap(),
        engram_id: CanonicalId::new("host-engram").unwrap(),
        instance_id: instance(),
    });
    let lease = lease(&engine);
    super::flight::seed_notes(&engine, &lease);
    let prompt = event(HostEvent::PromptSubmitted {
        prompt: "restore the durable session".into(),
    });

    let answered = submit(&engine, &lease, "host-context", &prompt, 1_500).unwrap();
    assert_eq!(answered.recording, HostSessionRecording::Metadata);
    let context = answered
        .additional_context
        .expect("the notes bear on the prompt");
    assert!(
        context.contains("Restore the durable session from its token."),
        "{context}"
    );
    assert!(context.len() as u64 <= answered.context_bytes_allowed);
    assert!(!rows(&engine, "rrflow-host-event")[0].contains_key("text"));
    // A session start carries no question, so nothing is added.
    let started = submit(
        &engine,
        &lease,
        "host-context-start",
        &event(HostEvent::SessionStarted {
            source: HostSessionSource::Resume,
        }),
        1_550,
    )
    .unwrap();
    assert_eq!(started.additional_context, None);

    prefer(
        &engine,
        &lease,
        0,
        HostSessionRecording::Content.level(),
        "host-context-on",
    );
    let kept = submit(&engine, &lease, "host-context-kept", &prompt, 1_600).unwrap();
    assert!(kept.flight_id.is_some());
    assert_eq!(kept.additional_context.as_deref(), Some(context.as_str()));
    // The hook is retried: the flight is found, and the retry is answered too.
    let replay = submit(&engine, &lease, "host-context-kept", &prompt, 1_700).unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.flight_id, kept.flight_id);
    assert!(replay.additional_context.is_some());
}

/// The operator turns the budget down to nothing, and nothing is added.
#[test]
fn a_context_budget_of_zero_adds_nothing() {
    let (_root, mut engine) = isolated_engine();
    engine.installed_engram = Some(InstalledEngramIdentity {
        project_id: CanonicalId::new("host-project").unwrap(),
        engram_id: CanonicalId::new("host-engram").unwrap(),
        instance_id: instance(),
    });
    let lease = lease(&engine);
    super::flight::seed_notes(&engine, &lease);
    let plan = engine
        .preview_project_configuration(
            &lease.session_id,
            &lease.token,
            &PreviewProjectConfiguration {
                expected_revision: 0,
                change: ConfigurationChange {
                    valid_from_unix_ms: 0,
                    valid_to_unix_ms: None,
                    settings: BTreeMap::from([(
                        ConfigurationSetting::HostSessionContextBytes,
                        NumericConfiguration {
                            minimum: None,
                            maximum: None,
                            preference: Some(0),
                        },
                    )]),
                },
            },
            &mutation_context(&id("host-budget-preview"), "p", "p"),
            1_001,
        )
        .unwrap();
    engine
        .apply_project_configuration(
            &lease.session_id,
            &lease.token,
            &ApplyProjectConfiguration {
                approved_plan_sha256: plan.plan_sha256.clone(),
                plan,
            },
            &mutation_context(&id("host-budget-apply"), "a", "a"),
            1_002,
        )
        .unwrap();
    let answered = submit(
        &engine,
        &lease,
        "host-no-context",
        &event(HostEvent::PromptSubmitted {
            prompt: "restore the durable session".into(),
        }),
        1_500,
    )
    .unwrap();
    assert_eq!(answered.context_bytes_allowed, 0);
    assert_eq!(answered.additional_context, None);
}
