use super::flight::session;
use super::*;
use rrd_contract::{AssembleContext, CloseMemory, ListMemories, ReadMemory, SaveMemory};
use rrflow_kv::Repositories;

type Outcome<T> = std::result::Result<T, ServiceError>;

fn name(text: &str) -> CanonicalId {
    CanonicalId::new(text).unwrap()
}

const INSTANCE_SCOPE: &str = "instance:test-instance";

fn save_request(body: &str) -> SaveMemory {
    SaveMemory {
        scope: INSTANCE_SCOPE.into(),
        kind: name("decision"),
        body: body.into(),
        source: Some("docs/roadmap/direction.md".into()),
        true_from_unix_ms: None,
        replaces: None,
    }
}

fn context(name: &str, key: Option<&str>) -> rrd_contract::RequestContext {
    rrd_contract::RequestContext {
        request_id: id(&format!("request-{name}")),
        operation_id: id(&format!("operation-{name}")),
        idempotency_key: key.map(id),
        deadline_unix_ms: None,
    }
}

fn save(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    key: &str,
    request: &SaveMemory,
    now: u64,
) -> Outcome<rrd_contract::MemoryResult> {
    engine.save_memory(
        &lease.session_id,
        &lease.token,
        request,
        &context(key, Some(key)),
        now,
    )
}

fn list(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    include_closed: bool,
) -> rrd_contract::MemoryPage {
    engine
        .list_memories(
            &lease.session_id,
            &lease.token,
            &ListMemories {
                scope: INSTANCE_SCOPE.into(),
                after_cursor: 0,
                limit: 256,
                max_storage_keys: 100_000,
                kind: None,
                include_closed,
            },
            &context("memory-list", None),
            3_000,
        )
        .unwrap()
}

fn read(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    memory_id: &CanonicalId,
) -> Outcome<rrd_contract::MemoryReadResult> {
    engine.read_memory(
        &lease.session_id,
        &lease.token,
        &ReadMemory {
            scope: INSTANCE_SCOPE.into(),
            memory_id: memory_id.clone(),
            max_storage_keys: 4_096,
        },
        &context("memory-read", None),
        3_000,
    )
}

fn close(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    memory_id: &CanonicalId,
    reason: Option<&str>,
    now: u64,
) -> Outcome<rrd_contract::MemoryResult> {
    engine.close_memory(
        &lease.session_id,
        &lease.token,
        &CloseMemory {
            scope: INSTANCE_SCOPE.into(),
            memory_id: memory_id.clone(),
            reason: reason.map(str::to_owned),
        },
        &context("memory-close", None),
        now,
    )
}

#[test]
fn a_memory_is_saved_as_given_replayed_by_its_key_and_read_back() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "memory-session");
    let body = "The engine is model-free:\nembeddings are made outside it.";

    let saved = save(&engine, &lease, "memory-one", &save_request(body), 1_200).unwrap();
    assert!(!saved.idempotent_replay);
    let memory = &saved.memory;
    assert_eq!(memory.body, body, "the body is kept as given");
    assert_eq!(memory.kind, name("decision"));
    assert_eq!(memory.source.as_deref(), Some("docs/roadmap/direction.md"));
    assert_eq!(memory.recorded_at_unix_ms, 1_200);
    assert_eq!(
        memory.true_from_unix_ms, 1_200,
        "true from when it was recorded, unless said"
    );
    assert!(!memory.is_closed());
    assert_eq!(memory.known_at_cursor, memory.memory_cursor);

    // The same session and key replay the row; a different body under that key
    // is a conflict and writes nothing.
    let replay = save(&engine, &lease, "memory-one", &save_request(body), 1_250).unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.memory, *memory);
    let after = engine.storage.runtime().cursor().unwrap();
    assert!(matches!(
        save(
            &engine,
            &lease,
            "memory-one",
            &save_request("another body"),
            1_260
        ),
        Err(ServiceError::IdempotencyConflict)
    ));
    assert_eq!(engine.storage.runtime().cursor().unwrap(), after);

    assert_eq!(
        read(&engine, &lease, &memory.memory_id).unwrap().memory,
        *memory
    );
    assert_eq!(list(&engine, &lease, false).memories, vec![memory.clone()]);
    assert!(matches!(
        read(&engine, &lease, &name("memory-that-is-not-there")),
        Err(ServiceError::MemoryNotFound)
    ));
}

#[test]
fn a_closed_memory_is_kept_and_leaves_the_list_of_open_ones() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "memory-close-session");
    let kept = save(&engine, &lease, "kept", &save_request("Stays true."), 1_200)
        .unwrap()
        .memory;
    let ended = save(
        &engine,
        &lease,
        "ended",
        &save_request("Was true once."),
        1_300,
    )
    .unwrap()
    .memory;

    let closed = close(
        &engine,
        &lease,
        &ended.memory_id,
        Some("no longer true"),
        1_400,
    )
    .unwrap();
    assert!(!closed.idempotent_replay);
    assert_eq!(closed.memory.closed_at_unix_ms, Some(1_400));
    assert_eq!(
        closed.memory.closed_reason.as_deref(),
        Some("no longer true")
    );
    assert_eq!(
        closed.memory.body, "Was true once.",
        "closing keeps the body"
    );
    assert_eq!(closed.memory.memory_cursor, ended.memory_cursor);
    assert!(closed.memory.known_at_cursor > ended.memory_cursor);

    assert_eq!(list(&engine, &lease, false).memories, vec![kept.clone()]);
    assert_eq!(
        list(&engine, &lease, true).memories,
        vec![kept, closed.memory.clone()]
    );
    assert_eq!(
        read(&engine, &lease, &ended.memory_id).unwrap().memory,
        closed.memory
    );

    // The same close replays; another close of a closed memory is refused.
    let again = close(
        &engine,
        &lease,
        &ended.memory_id,
        Some("no longer true"),
        1_500,
    )
    .unwrap();
    assert!(again.idempotent_replay);
    assert_eq!(again.memory, closed.memory);
    assert!(matches!(
        close(
            &engine,
            &lease,
            &ended.memory_id,
            Some("a different reason"),
            1_600
        ),
        Err(ServiceError::MemoryClosed)
    ));
    assert!(matches!(
        close(
            &engine,
            &lease,
            &name("memory-that-is-not-there"),
            None,
            1_700
        ),
        Err(ServiceError::MemoryNotFound)
    ));
}

#[test]
fn a_memory_that_replaces_another_closes_it_in_the_same_commit() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "memory-replace-session");
    let old = save(
        &engine,
        &lease,
        "old",
        &save_request("Vectors come from a local model."),
        1_200,
    )
    .unwrap()
    .memory;
    let before = engine.storage.runtime().cursor().unwrap();

    let mut request = save_request("Vectors come from outside the engine.");
    request.replaces = Some(old.memory_id.clone());
    let new = save(&engine, &lease, "new", &request, 1_300)
        .unwrap()
        .memory;
    assert_eq!(new.replaces, Some(old.memory_id.clone()));
    assert_eq!(
        engine.storage.runtime().cursor().unwrap(),
        before + 2,
        "one commit holds the closing version and the new memory"
    );

    let closed = read(&engine, &lease, &old.memory_id).unwrap().memory;
    assert_eq!(closed.closed_at_unix_ms, Some(1_300));
    assert_eq!(closed.closed_reason.as_deref(), Some("replaced"));
    assert_eq!(closed.replaced_by, Some(new.memory_id.clone()));
    assert_eq!(closed.body, old.body);
    assert_eq!(list(&engine, &lease, false).memories, vec![new.clone()]);

    // What is already closed, or was never saved, cannot be replaced, and the
    // refused save writes nothing.
    let after = engine.storage.runtime().cursor().unwrap();
    let mut twice = save_request("A second replacement.");
    twice.replaces = Some(old.memory_id.clone());
    assert!(matches!(
        save(&engine, &lease, "twice", &twice, 1_400),
        Err(ServiceError::MemoryClosed)
    ));
    let mut unknown = save_request("Replaces nothing that exists.");
    unknown.replaces = Some(name("memory-that-is-not-there"));
    assert!(matches!(
        save(&engine, &lease, "unknown", &unknown, 1_500),
        Err(ServiceError::MemoryNotFound)
    ));
    assert_eq!(engine.storage.runtime().cursor().unwrap(), after);
}

#[test]
fn memories_saved_by_many_sessions_at_the_same_moment_are_all_kept() {
    const WRITERS: usize = 12;
    const EACH: usize = 6;
    let (_root, engine) = isolated_engine();
    let leases: Vec<_> = (0..WRITERS)
        .map(|writer| session(&engine, &format!("concurrent-memory-{writer}")))
        .collect();

    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = leases
            .iter()
            .enumerate()
            .map(|(writer, lease)| {
                let engine = &engine;
                scope.spawn(move || {
                    (0..EACH)
                        .filter_map(|index| {
                            let key = format!("writer-{writer}-memory-{index}");
                            save(
                                engine,
                                lease,
                                &key,
                                &save_request(&format!("Writer {writer} remembers {index}.")),
                                2_000,
                            )
                            .err()
                            .map(|error| format!("{key}: {error}"))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect()
    });
    assert_eq!(
        failures,
        Vec::<String>::new(),
        "no save is refused for having raced another"
    );

    let page = list(&engine, &leases[0], false);
    assert_eq!(page.memories.len(), WRITERS * EACH);
    assert!(!page.truncated);
    let bodies: std::collections::BTreeSet<_> = page
        .memories
        .iter()
        .map(|memory| memory.body.clone())
        .collect();
    for writer in 0..WRITERS {
        for index in 0..EACH {
            assert!(bodies.contains(&format!("Writer {writer} remembers {index}.")));
        }
    }
    let cursors: std::collections::BTreeSet<_> = page
        .memories
        .iter()
        .map(|memory| memory.memory_cursor)
        .collect();
    assert_eq!(
        cursors.len(),
        WRITERS * EACH,
        "each memory has a place of its own in the log"
    );
}

#[test]
fn a_saved_memory_survives_the_engine_closing_and_opening_again() {
    let (root, engine) = isolated_engine();
    let lease = session(&engine, "memory-reopen-session");
    let saved = save(
        &engine,
        &lease,
        "durable",
        &save_request("Survives a restart."),
        1_200,
    )
    .unwrap()
    .memory;
    drop(engine);

    let engine = RrdEngine::open(root.path(), instance(), TOKEN_KEY).unwrap();
    let lease = session(&engine, "memory-after-reopen");
    assert_eq!(
        read(&engine, &lease, &saved.memory_id).unwrap().memory,
        saved
    );
}

#[test]
fn a_saved_memory_is_found_by_its_words_through_context() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "memory-context-session");
    let saved = save(
        &engine,
        &lease,
        "findable",
        &save_request("The quartermaster keeps the lantern oil."),
        1_200,
    )
    .unwrap()
    .memory;
    let packet = engine
        .assemble_context(
            &lease.session_id,
            &lease.token,
            &AssembleContext {
                scope: INSTANCE_SCOPE.into(),
                query: "lantern oil quartermaster".into(),
                valid_at: 1_300,
                seeds: Vec::new(),
                max_graph_depth: 0,
                max_items: 8,
                max_output_bytes: 64 * 1024,
                max_storage_keys: 4_096,
            },
            1_300,
            "request-memory-context",
            "operation-memory-context",
        )
        .unwrap();
    packet.validate().unwrap();
    let found: Vec<&str> = packet
        .items
        .iter()
        .map(|item| item.identity.as_str())
        .collect();
    assert!(
        found
            .iter()
            .any(|identity| identity.contains(saved.memory_id.as_str())),
        "the memory is among what context found: {found:?}"
    );
}
