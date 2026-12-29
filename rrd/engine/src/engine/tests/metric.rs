use super::flight::session;
use super::*;
use rrd_contract::{ReadMetrics, RequestContext, SaveMemory};

const SCOPE: &str = "instance:test-instance";

fn context(name: &str) -> RequestContext {
    RequestContext {
        request_id: id(&format!("request-{name}")),
        operation_id: id(&format!("operation-{name}")),
        idempotency_key: Some(id(&format!("key-{name}"))),
        deadline_unix_ms: None,
    }
}

fn metrics(engine: &RrdEngine, lease: &rrd_contract::SessionLease) -> rrd_contract::MetricSnapshot {
    engine
        .read_metrics(
            &lease.session_id,
            &lease.token,
            &ReadMetrics {
                scope: SCOPE.into(),
            },
            &context("metrics"),
            1_700,
        )
        .unwrap()
}

#[test]
fn requests_are_counted_by_operation_and_outcome_and_are_in_flight_until_answered() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "metric-operations");
    assert!(metrics(&engine, &lease).operations.is_empty());

    engine.measure_operation("memory-save").answered(true);
    engine.measure_operation("memory-save").answered(false);
    engine.measure_operation("memory-list").answered(true);
    let open = engine.measure_operation("memory-save");

    let snapshot = metrics(&engine, &lease);
    let names: Vec<&str> = snapshot
        .operations
        .iter()
        .map(|operation| operation.operation.as_str())
        .collect();
    assert_eq!(names, ["memory-list", "memory-save"]);
    let saves = &snapshot.operations[1];
    assert_eq!((saves.succeeded, saves.refused, saves.in_flight), (1, 1, 1));
    assert_eq!(saves.duration.observations(), 2);
    assert_eq!(snapshot.instance_id.as_str(), "test-instance");
    assert!(snapshot.measured_since_unix_ms <= snapshot.observed_at_unix_ms);

    open.answered(true);
    let saves = metrics(&engine, &lease).operations.remove(1);
    assert_eq!((saves.succeeded, saves.in_flight), (2, 0));
}

#[test]
fn a_write_is_one_admitted_writer_with_its_wait_and_the_slot_is_free_afterwards() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "metric-writer");
    let before = metrics(&engine, &lease).writer_slot;

    engine
        .save_memory(
            &lease.session_id,
            &lease.token,
            &SaveMemory {
                scope: SCOPE.into(),
                kind: rrd_contract::CanonicalId::new("note").unwrap(),
                body: "the writer slot is measured".into(),
                source: None,
                true_from_unix_ms: None,
                replaces: None,
            },
            &context("save"),
            1_600,
        )
        .unwrap();

    let after = metrics(&engine, &lease).writer_slot;
    assert_eq!(after.admitted, before.admitted + 1);
    assert_eq!(after.refused, before.refused);
    assert_eq!(after.wait.observations(), after.admitted);
    assert!(!after.held);
    assert_eq!(after.waiting, 0);
    // The save is named as the kind of work that held the slot, once.
    let saves = after
        .holders
        .iter()
        .find(|holder| holder.work == "SaveMemory")
        .expect("the save held the slot");
    assert_eq!(saves.held.observations(), 1);
    assert!(before
        .holders
        .iter()
        .all(|holder| holder.work != "SaveMemory"));
    let released: u64 = after
        .holders
        .iter()
        .map(|holder| holder.held.observations())
        .sum();
    assert_eq!(released, after.admitted, "every writer gave the slot back");
}

#[test]
fn the_read_needs_a_session_and_the_instance_scope() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "metric-scope");
    let read = |scope: &str, token: &CorrelationId| {
        engine.read_metrics(
            &lease.session_id,
            token,
            &ReadMetrics {
                scope: scope.into(),
            },
            &context("refused"),
            1_700,
        )
    };
    assert!(read("instance:another-instance", &lease.token).is_err());
    assert!(read("", &lease.token).is_err());
    assert!(read(SCOPE, &CorrelationId::new("not-the-token").unwrap()).is_err());
}
