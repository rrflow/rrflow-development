use super::flight::session;
use super::*;
use rrd_contract::{
    DeveloperFeature, DeveloperFeaturePhase, ListDeveloperFeatures, ReadProjectBranches,
    RequestContext, SetDeveloperFeature,
};
use rrflow_kv::Repositories;

const SCOPE: &str = "instance:test-instance";

fn context(name: &str) -> RequestContext {
    RequestContext {
        request_id: id(&format!("request-{name}")),
        operation_id: id(&format!("operation-{name}")),
        idempotency_key: Some(id(&format!("key-{name}"))),
        deadline_unix_ms: None,
    }
}

fn state(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
) -> rrd_contract::DeveloperFeatureState {
    engine
        .list_developer_features(
            &lease.session_id,
            &lease.token,
            &ListDeveloperFeatures {
                scope: SCOPE.into(),
            },
            &context("list"),
            1_500,
        )
        .unwrap()
        .features
        .remove(0)
}

fn set(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    enabled: bool,
    expected_revision: u64,
    now: u64,
) -> std::result::Result<rrd_contract::DeveloperFeatureResult, ServiceError> {
    engine.set_developer_feature(
        &lease.session_id,
        &lease.token,
        &SetDeveloperFeature {
            scope: SCOPE.into(),
            feature: DeveloperFeature::ProjectBranches,
            enabled,
            expected_revision,
        },
        &context("set"),
        now,
    )
}

fn branches(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
) -> std::result::Result<rrd_contract::ProjectBranches, ServiceError> {
    engine.read_project_branches(
        &lease.session_id,
        &lease.token,
        &ReadProjectBranches {
            scope: SCOPE.into(),
        },
        &context("branches"),
        1_600,
    )
}

#[test]
fn a_feature_starts_at_its_baseline_and_is_refused_and_counted_while_off() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "feature-baseline");
    let before = state(&engine, &lease);
    assert_eq!(before.feature, DeveloperFeature::ProjectBranches);
    assert_eq!(before.phase, DeveloperFeaturePhase::Experimental);
    assert!(!before.enabled && !before.enabled_by_default);
    assert_eq!((before.revision, before.changed_at_unix_ms), (0, None));
    assert_eq!(
        (before.uses_since_start, before.refused_since_start),
        (0, 0)
    );

    assert!(matches!(
        branches(&engine, &lease),
        Err(ServiceError::DeveloperFeatureOff("project-branches"))
    ));
    let after = state(&engine, &lease);
    assert_eq!((after.uses_since_start, after.refused_since_start), (0, 1));
    assert_eq!(after.last_used_at_unix_ms, None);
}

#[test]
fn a_change_is_one_record_seen_by_the_next_call_and_guarded_by_its_revision() {
    let (root, engine) = isolated_engine();
    let lease = session(&engine, "feature-change");

    let on = set(&engine, &lease, true, 0, 1_200).unwrap();
    assert!(on.changed && on.feature.enabled);
    assert_eq!(on.feature.changed_at_unix_ms, Some(1_200));
    assert!(on.feature.revision > 0);
    assert_eq!(state(&engine, &lease), on.feature);

    // The value it already has writes nothing.
    let cursor = engine.storage.runtime().cursor().unwrap();
    let same = set(&engine, &lease, true, on.feature.revision, 1_250).unwrap();
    assert!(!same.changed);
    assert_eq!(engine.storage.runtime().cursor().unwrap(), cursor);

    // A caller that last saw an older revision is refused.
    assert!(matches!(
        set(&engine, &lease, false, 0, 1_300),
        Err(ServiceError::StorageConflict(_))
    ));
    assert!(state(&engine, &lease).enabled);

    // On, the feature is reached and counted. This engine has no installed
    // project, so the read itself says so.
    assert!(matches!(
        branches(&engine, &lease),
        Err(ServiceError::Contract(_))
    ));
    let used = state(&engine, &lease);
    assert_eq!((used.uses_since_start, used.refused_since_start), (1, 0));
    assert_eq!(used.last_used_at_unix_ms, Some(1_600));

    let off = set(&engine, &lease, false, on.feature.revision, 1_700).unwrap();
    assert!(off.changed && !off.feature.enabled);
    assert!(off.feature.revision > on.feature.revision);

    // The switch is durable; the counts belong to the process.
    drop(engine);
    let engine = RrdEngine::open(root.path(), instance(), TOKEN_KEY).unwrap();
    let lease = session(&engine, "feature-reopen");
    let reopened = state(&engine, &lease);
    assert!(!reopened.enabled);
    assert_eq!(reopened.revision, off.feature.revision);
    assert_eq!(reopened.uses_since_start, 0);
}
