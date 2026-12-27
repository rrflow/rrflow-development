//! Memories through the tool server an assistant talks to: one process over
//! the installed engine, and several processes over one running engine.

use rrd_contract::{InstallationTargetKind, MemoryPage, MemoryReadResult, MemoryResult};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use serde_json::{json, Value};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

fn distribution_executable() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")
}

fn install(project: &Path, executable: &Path) {
    std::fs::write(project.join("README.md"), "MCP memory project\n").unwrap();
    let preview = RrdEngine::plan_installation(
        project,
        InstallationTargetKind::ExistingProject,
        &RrdEngine::generate_installation_identity().unwrap(),
        "default",
        None,
        executable,
    )
    .unwrap();
    RrdEngine::apply_installation(
        project,
        InstallationTargetKind::ExistingProject,
        &preview,
        &preview.installation.plan_sha256,
        executable,
    )
    .unwrap();
}

fn make_private(path: &Path) {
    #[cfg(not(unix))]
    let _ = path;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}

fn call(id: usize, tool: &str, arguments: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":tool,"arguments":arguments}})
}

fn send(child: &mut Child, requests: &[Value]) {
    for request in requests {
        serde_json::to_writer(child.stdin.as_mut().unwrap(), request).unwrap();
        child.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
    }
    drop(child.stdin.take());
}

/// Every answer the process gave, each one a successful tool result's text.
fn answers(child: Child) -> Vec<String> {
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let response: Value = serde_json::from_str(line).unwrap();
            assert_eq!(response["result"]["isError"], false, "{response}");
            response["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn embedded(project: &Path, executable: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_rrflow-mcp"))
        .arg("embedded")
        .arg("--project")
        .arg(project)
        .arg("--distribution-executable")
        .arg(executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn a_memory_saved_through_the_tool_server_is_there_for_the_next_process() {
    let project = tempfile::tempdir().unwrap();
    let executable = distribution_executable();
    install(project.path(), &executable);

    let mut first = embedded(project.path(), &executable);
    send(
        &mut first,
        &[
            call(
                1,
                "rrflow_memory_save",
                json!({"body":"Vectors come from a local model.","kind":"decision","idempotency_key":"first-decision"}),
            ),
            call(
                2,
                "rrflow_memory_save",
                json!({"body":"Vectors come from a local model.","kind":"decision","idempotency_key":"first-decision"}),
            ),
        ],
    );
    let saved = answers(first);
    let old: MemoryResult = serde_json::from_str(&saved[0]).unwrap();
    let replay: MemoryResult = serde_json::from_str(&saved[1]).unwrap();
    assert!(!old.idempotent_replay);
    assert!(
        replay.idempotent_replay,
        "the same key names the same memory"
    );
    assert_eq!(replay.memory, old.memory);
    assert_eq!(old.memory.kind.as_str(), "decision");

    // Another process, later: it replaces the memory, then reads both.
    let mut second = embedded(project.path(), &executable);
    send(
        &mut second,
        &[
            call(
                1,
                "rrflow_memory_save",
                json!({"body":"Vectors come from outside the engine.","kind":"decision","replaces":old.memory.memory_id.as_str()}),
            ),
            call(2, "rrflow_memory_list", json!({})),
            call(
                3,
                "rrflow_memory_read",
                json!({"memory_id":old.memory.memory_id.as_str()}),
            ),
            call(4, "rrflow_memory_list", json!({"include_closed":true})),
        ],
    );
    let later = answers(second);
    let new: MemoryResult = serde_json::from_str(&later[0]).unwrap();
    let open: MemoryPage = serde_json::from_str(&later[1]).unwrap();
    let closed: MemoryReadResult = serde_json::from_str(&later[2]).unwrap();
    let all: MemoryPage = serde_json::from_str(&later[3]).unwrap();
    assert_eq!(open.memories, vec![new.memory.clone()]);
    assert_eq!(closed.memory.body, "Vectors come from a local model.");
    assert_eq!(
        closed.memory.replaced_by,
        Some(new.memory.memory_id.clone())
    );
    assert_eq!(all.memories.len(), 2);

    let mut third = embedded(project.path(), &executable);
    send(
        &mut third,
        &[
            call(
                1,
                "rrflow_memory_close",
                json!({"memory_id":new.memory.memory_id.as_str(),"reason":"no longer true"}),
            ),
            call(2, "rrflow_memory_list", json!({})),
        ],
    );
    let last = answers(third);
    let ended: MemoryResult = serde_json::from_str(&last[0]).unwrap();
    assert_eq!(
        ended.memory.closed_reason.as_deref(),
        Some("no longer true")
    );
    assert_eq!(
        ended.memory.body, new.memory.body,
        "closing keeps the memory"
    );
    let none: MemoryPage = serde_json::from_str(&last[1]).unwrap();
    assert!(none.memories.is_empty());
}

#[test]
fn several_assistant_processes_save_to_one_running_engine_at_the_same_moment() {
    const PROCESSES: usize = 6;
    const EACH: usize = 8;
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let executable = distribution_executable();
    install(&project, &executable);
    let locator = RrdEngine::read_project_locator(&project).unwrap();
    let credential = RrdEngine::read_installed_api_key(&project).unwrap();

    let engine = RrdEngine::open_installed(&project, &executable).unwrap();
    let server = RrdHttpServer::bind(engine, "127.0.0.1:0".parse().unwrap()).unwrap();
    let address = server.local_addr();
    let (shutdown, receiver) = tokio::sync::oneshot::channel();
    let server_thread = std::thread::spawn(move || {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(server.serve_until(async move {
                let _ = receiver.await;
            }))
    });
    let api_key_file = temporary.path().join("mcp-api-key");
    std::fs::write(&api_key_file, credential.credential()).unwrap();
    make_private(&api_key_file);
    let assistant = || {
        Command::new(env!("CARGO_BIN_EXE_rrflow-mcp"))
            .arg("daemon")
            .arg("--url")
            .arg(format!("http://{address}"))
            .arg("--instance")
            .arg(locator.identity.instance_id.as_str())
            .arg("--principal")
            .arg(credential.principal_id.as_str())
            .arg("--api-key-file")
            .arg(&api_key_file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };

    // Every process is started, and handed all its saves, before any is read:
    // they write to the one engine at the same time.
    let mut running: Vec<Child> = (0..PROCESSES).map(|_| assistant()).collect();
    for (process, child) in running.iter_mut().enumerate() {
        let saves: Vec<Value> = (0..EACH)
            .map(|index| {
                call(
                    index,
                    "rrflow_memory_save",
                    json!({"body":format!("Process {process} remembers {index}."),"source":format!("assistant-{process}")}),
                )
            })
            .collect();
        send(child, &saves);
    }
    let mut saved = std::collections::BTreeSet::new();
    for child in running {
        let results = answers(child);
        assert_eq!(results.len(), EACH, "no save was refused or lost");
        for text in results {
            let result: MemoryResult = serde_json::from_str(&text).unwrap();
            assert!(!result.idempotent_replay);
            saved.insert(result.memory.memory_id);
        }
    }
    assert_eq!(saved.len(), PROCESSES * EACH);

    let mut reader = assistant();
    send(
        &mut reader,
        &[call(1, "rrflow_memory_list", json!({"limit":256}))],
    );
    let page: MemoryPage = serde_json::from_str(&answers(reader)[0]).unwrap();

    // Read and close travel the same road: tool, client, server, engine.
    let one = page.memories[0].memory_id.as_str();
    let mut closer = assistant();
    send(
        &mut closer,
        &[
            call(
                1,
                "rrflow_memory_close",
                json!({"memory_id":one,"reason":"checked"}),
            ),
            call(2, "rrflow_memory_read", json!({"memory_id":one})),
        ],
    );
    let closing = answers(closer);
    let closed: MemoryResult = serde_json::from_str(&closing[0]).unwrap();
    let read: MemoryReadResult = serde_json::from_str(&closing[1]).unwrap();
    assert_eq!(read.memory, closed.memory);
    assert_eq!(read.memory.closed_reason.as_deref(), Some("checked"));
    assert_eq!(read.memory.body, page.memories[0].body);
    assert!(!page.truncated);
    let bodies: std::collections::BTreeSet<_> = page
        .memories
        .iter()
        .map(|memory| memory.body.clone())
        .collect();
    for process in 0..PROCESSES {
        for index in 0..EACH {
            assert!(
                bodies.contains(&format!("Process {process} remembers {index}.")),
                "process {process} memory {index} is in the engine"
            );
        }
    }
    assert_eq!(page.memories.len(), PROCESSES * EACH);
    assert!(page.memories.iter().all(|memory| memory
        .writer
        .as_ref()
        .map(|writer| writer.as_str())
        == Some("local-operator")));

    shutdown.send(()).unwrap();
    server_thread.join().unwrap().unwrap();
}
