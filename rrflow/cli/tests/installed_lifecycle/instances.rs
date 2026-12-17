//! The per-user instance registry, `rrflow instances` and `rrflow stop`.

use super::*;

pub(super) struct Installed {
    pub(super) project: PathBuf,
    pub(super) instance_id: String,
    plan_file: PathBuf,
    plan_sha256: String,
}

impl Installed {
    pub(super) fn project_arg(&self) -> &str {
        self.project.to_str().unwrap()
    }

    fn apply_args<'a>(&'a self, registry: &'a str) -> [&'a str; 11] {
        [
            "--instance-registry",
            registry,
            "install",
            "apply",
            "--mode",
            "existing",
            "--project",
            self.project_arg(),
            "--plan",
            self.plan_file.to_str().unwrap(),
            "--expect",
        ]
    }
}

/// Plans an installation of a new project below `root` without applying it.
pub(super) fn plan_project(root: &Path, name: &str) -> Installed {
    let project = root.join(name);
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("README.md"), format!("{name}\n")).unwrap();
    let identity = invoke(&["install", "identity"]);
    assert_success(&identity, "allocate installation identity");
    let identity: serde_json::Value = serde_json::from_slice(&identity.stdout).unwrap();
    let plan = invoke(&[
        "install",
        "plan",
        "--identity",
        identity["installation_identity"].as_str().unwrap(),
        "--mode",
        "existing",
        "--project",
        project.to_str().unwrap(),
    ]);
    assert_success(&plan, "install plan");
    let plan_file = root.join(format!("{name}-install-plan.json"));
    std::fs::write(&plan_file, &plan.stdout).unwrap();
    let preview: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    Installed {
        project,
        instance_id: preview["installation"]["target"]["instance_id"]
            .as_str()
            .unwrap()
            .to_owned(),
        plan_file,
        plan_sha256: preview["installation"]["plan_sha256"]
            .as_str()
            .unwrap()
            .to_owned(),
    }
}

pub(super) fn apply(installed: &Installed, registry: &str, json: bool) -> Output {
    let mut args = Vec::new();
    if json {
        args.push("--json");
    }
    args.extend(installed.apply_args(registry));
    args.push(&installed.plan_sha256);
    invoke(&args)
}

/// Proves that a server accepts connections and answers HTTP, without the
/// authenticated discovery `rrflow ready` runs.
pub(super) fn answers_http(address: &str) -> bool {
    let mut stream = TcpStream::connect(address).expect("connect to the served address");
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream
        .write_all(b"GET /v1/health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    response.starts_with(b"HTTP/1.1 ")
}

/// The one registry entry of an instance, whatever its project root digest is.
fn entry_file(registry: &Path, instance_id: &str) -> PathBuf {
    let mut files: Vec<PathBuf> = std::fs::read_dir(registry)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with(&format!("{instance_id}."))
        })
        .collect();
    assert_eq!(files.len(), 1, "one entry for {instance_id}: {files:?}");
    files.remove(0)
}

fn canonical(project: &Path) -> String {
    std::fs::canonicalize(project)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

pub(super) fn listed(registry: &str, captured: &mut Vec<u8>) -> serde_json::Value {
    let output = invoke(&["--json", "--instance-registry", registry, "instances"]);
    capture_output(&output, captured);
    assert_success(&output, "list instances");
    serde_json::from_slice(&output.stdout).unwrap()
}

pub(super) fn stop(
    project: &str,
    extra: &[&str],
    captured: &mut Vec<u8>,
) -> (Output, serde_json::Value) {
    let mut args = vec!["--json", "stop", "--project", project];
    args.extend_from_slice(extra);
    let output = invoke(&args);
    capture_output(&output, captured);
    let report = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "stop must answer with JSON: {error}: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output, report)
}

/// One `rrflow serve` serves two installed projects under their names. Each
/// keeps its own identity and credential, a request must say which it is for,
/// stopping one leaves the other served, and the process ends with the last.
#[test]
fn one_serve_process_serves_two_named_projects_and_stops_each_alone() {
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("state").join("instances");
    let registry = registry_path.to_str().unwrap();
    let mut captured = Vec::new();
    let alpha = plan_project(root.path(), "alpha");
    let beta = plan_project(root.path(), "beta");
    for installed in [&alpha, &beta] {
        let applied = apply(installed, registry, false);
        capture_output(&applied, &mut captured);
        assert_success(&applied, "install apply");
    }
    assert_ne!(alpha.instance_id, beta.instance_id);

    // More than one project must each have a name, and no name twice.
    let unnamed = invoke(&[
        "serve",
        "--project",
        alpha.project_arg(),
        "--project",
        beta.project_arg(),
        "--bind",
        "127.0.0.1:0",
    ]);
    assert!(!unnamed.status.success());
    assert!(
        String::from_utf8_lossy(&unnamed.stderr).contains("NAMESPACE::PROJECT=PATH"),
        "{}",
        String::from_utf8_lossy(&unnamed.stderr)
    );
    let twice = invoke(&[
        "serve",
        "--project",
        &format!("lab::alpha={}", alpha.project_arg()),
        "--project",
        &format!("lab::alpha={}", beta.project_arg()),
        "--bind",
        "127.0.0.1:0",
    ]);
    assert!(!twice.status.success());
    assert!(String::from_utf8_lossy(&twice.stderr).contains("given twice"));
    for installed in [&alpha, &beta] {
        assert_eq!(
            RrdEngine::read_serving_record(&installed.project).unwrap(),
            None,
            "a refused serve publishes nothing"
        );
    }

    for name in ["lab", "archive"] {
        let (output, _) = namespace(registry, &["create", name], &mut captured);
        assert_success(&output, "create a namespace");
    }
    let (mut served, address) = RunningEngine::start_named(
        &[("lab::alpha", &alpha.project), ("lab::beta", &beta.project)],
        &mut captured,
        |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        },
    );
    let projects = served.announcement["projects"].as_array().unwrap().clone();
    assert_eq!(projects[0]["project_root"], canonical(&alpha.project));
    assert_eq!(projects[1]["project_root"], canonical(&beta.project));
    for project in &projects {
        assert_eq!(project["instance_registry"]["status"], "recorded");
    }

    // Each project has a serving record of its own, naming the one process.
    for installed in [&alpha, &beta] {
        let record = RrdEngine::read_serving_record(&installed.project)
            .unwrap()
            .expect("each served project publishes its record");
        assert_eq!(record.url, format!("http://{address}"));
        assert_eq!(record.process_id, served.child.id());
        assert_eq!(record.instance_id.as_str(), installed.instance_id);
    }
    // Each record says the name its project is served under.
    for (installed, name) in [(&alpha, "lab::alpha"), (&beta, "lab::beta")] {
        let record = RrdEngine::read_serving_record(&installed.project)
            .unwrap()
            .unwrap();
        assert_eq!(record.served_as.as_deref(), Some(name));
    }
    let listing = listed(registry, &mut captured);
    let serving: Vec<&serde_json::Value> = listing["instances"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|instance| instance["serving_published"] == true)
        .collect();
    assert_eq!(serving.len(), 2);
    for instance in &serving {
        assert_eq!(instance["endpoint"], format!("http://{address}"));
        assert_eq!(instance["process_id"], served.child.id());
    }
    let mut names: Vec<&str> = serving
        .iter()
        .map(|instance| instance["served_as"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["lab::alpha", "lab::beta"]);

    // A real client proves each project under its name with that project's
    // own credential, and is answered by that project's engine.
    let prove = |installed: &Installed, served_as: Option<&str>| {
        let mut args = vec![
            "--json",
            "ready",
            "--project",
            installed.project_arg(),
            "--address",
            &address,
        ];
        if let Some(name) = served_as {
            args.extend(["--served-as", name]);
        }
        invoke(&args)
    };
    for (installed, name) in [(&alpha, "lab::alpha"), (&beta, "lab::beta")] {
        let output = prove(installed, Some(name));
        capture_output(&output, &mut captured);
        assert_success(&output, "prove a named project");
        let ready: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(ready["status"], "ready");
        assert_eq!(
            ready["capabilities"]["instance"]["id"],
            installed.instance_id.as_str()
        );
        assert_eq!(ready["authentication"]["session_closed"], true);
    }
    // With no name given, the project's own record says it, so a person
    // proves a project the same way whether or not it shares its process.
    for installed in [&alpha, &beta] {
        for with_address in [false, true] {
            let mut args = vec!["--json", "ready", "--project", installed.project_arg()];
            if with_address {
                args.extend(["--address", &address]);
            }
            let output = invoke(&args);
            capture_output(&output, &mut captured);
            assert_success(&output, "prove a project by its record");
            let ready: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                ready["capabilities"]["instance"]["id"],
                installed.instance_id.as_str()
            );
        }
    }
    // A request that names no project is refused by a server of several,
    // before any project sees it.
    let unnamed = {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(&address).unwrap();
        write!(
            stream,
            "GET /v1/capabilities HTTP/1.1\r\nhost: {address}\r\nconnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    };
    assert!(unnamed.starts_with("HTTP/1.1 400"), "{unnamed}");
    assert!(unnamed.contains("project_required"), "{unnamed}");
    for installed in [&alpha, &beta] {
        assert!(
            !unnamed.contains(&installed.instance_id),
            "a refusal names no project"
        );
    }
    // One project's identity and credential do not open the other.
    let crossed = prove(&alpha, Some("lab::beta"));
    capture_output(&crossed, &mut captured);
    assert!(
        !crossed.status.success(),
        "alpha's credential must not prove beta"
    );
    // A name the process does not serve is refused.
    let absent = prove(&alpha, Some("lab::gamma"));
    capture_output(&absent, &mut captured);
    assert!(!absent.status.success());

    // Stopping beta leaves alpha served by the same process.
    let (output, report) = stop(beta.project_arg(), &[], &mut captured);
    assert_success(&output, "stop one of two served projects");
    assert_eq!(report["status"], "stopped");
    assert_eq!(report["process_id"], served.child.id());
    assert_eq!(RrdEngine::read_serving_record(&beta.project).unwrap(), None);
    let output = prove(&alpha, Some("lab::alpha"));
    capture_output(&output, &mut captured);
    assert_success(&output, "alpha is still served");
    assert!(!prove(&beta, Some("lab::beta")).status.success());
    let listing = listed(registry, &mut captured);
    for (installed, serving) in [(&alpha, true), (&beta, false)] {
        let entry = listing["instances"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["instance_id"] == installed.instance_id.as_str())
            .unwrap();
        assert_eq!(entry["serving_record_present"], serving, "{entry}");
    }

    // It can join the same process again, under another name.
    let (output, proposed) = attach(
        registry,
        &[
            "propose",
            "--project",
            beta.project_arg(),
            "--to",
            alpha.project_arg(),
            "--as",
            "archive::beta",
            "--by",
            "the test",
        ],
        &mut captured,
    );
    assert_success(&output, "propose beta again");
    let (output, attached) = attach(
        registry,
        &[
            "approve",
            "--project",
            beta.project_arg(),
            "--expect",
            proposed["proposal_sha256"].as_str().unwrap(),
        ],
        &mut captured,
    );
    assert_success(&output, "attach beta again");
    assert_eq!(attached["served_as"], "archive::beta");
    assert_success(&prove(&beta, Some("archive::beta")), "beta answers again");

    // The process ends with its last project, whichever that is.
    for installed in [&alpha, &beta] {
        let (output, report) = stop(installed.project_arg(), &[], &mut captured);
        assert_success(&output, "stop a served project");
        assert_eq!(report["status"], "stopped");
    }
    served.finish_stopped(&mut captured);
    for installed in [&alpha, &beta] {
        assert_eq!(
            RrdEngine::read_serving_record(&installed.project).unwrap(),
            None,
            "a stopped project leaves no record"
        );
    }
    let listing = listed(registry, &mut captured);
    assert!(listing["instances"]
        .as_array()
        .unwrap()
        .iter()
        .all(|instance| instance["serving_published"] == false));
    for installed in [&alpha, &beta] {
        let credential = RrdEngine::read_installed_api_key(&installed.project).unwrap();
        assert!(!String::from_utf8_lossy(&captured).contains(credential.credential()));
    }
}

fn attach(registry: &str, args: &[&str], captured: &mut Vec<u8>) -> (Output, serde_json::Value) {
    let mut all = vec!["--json", "--instance-registry", registry, "attach"];
    all.extend_from_slice(args);
    let output = invoke(&all);
    capture_output(&output, captured);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(serde_json::Value::Null);
    (output, report)
}

/// A project joins a process that is already serving. Anyone may propose it,
/// which changes nothing; only an approval that names that proposal's digest
/// attaches it. The serving process then serves it under the approved name
/// beside the project it had, and says why when it will not.
#[test]
fn a_proposed_project_is_attached_to_a_running_process_only_once_approved() {
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("state").join("instances");
    let registry = registry_path.to_str().unwrap();
    let mut captured = Vec::new();
    let alpha = plan_project(root.path(), "alpha");
    let beta = plan_project(root.path(), "beta");
    let gamma = plan_project(root.path(), "gamma");
    for installed in [&alpha, &beta, &gamma] {
        let applied = apply(installed, registry, false);
        capture_output(&applied, &mut captured);
        assert_success(&applied, "install apply");
    }
    let served_record =
        |installed: &Installed| RrdEngine::read_serving_record(&installed.project).unwrap();
    let prove =
        |installed: &Installed| invoke(&["--json", "ready", "--project", installed.project_arg()]);

    // A proposal needs a target that is an installed project, and a name.
    let (output, _) = attach(
        registry,
        &[
            "propose",
            "--project",
            beta.project_arg(),
            "--to",
            alpha.project_arg(),
            "--as",
            "Lab::Beta",
            "--by",
            "ai-session-7",
        ],
        &mut captured,
    );
    assert!(!output.status.success(), "a malformed name is refused");

    for name in ["lab", "archive"] {
        let (output, _) = namespace(registry, &["create", name], &mut captured);
        assert_success(&output, "create a namespace");
    }
    let (mut served, address) = RunningEngine::start_named(
        &[("lab::alpha", &alpha.project)],
        &mut captured,
        |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        },
    );

    // Nothing is waiting, so there is nothing to approve.
    let (output, _) = attach(
        registry,
        &[
            "approve",
            "--project",
            beta.project_arg(),
            "--expect",
            &"0".repeat(64),
            "--wait-ms",
            "500",
        ],
        &mut captured,
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no proposal waiting"));

    // An AI proposes. The proposal is recorded and nothing is attached.
    let (output, proposed) = attach(
        registry,
        &[
            "propose",
            "--project",
            beta.project_arg(),
            "--to",
            alpha.project_arg(),
            "--as",
            "lab::beta",
            "--by",
            "ai-session-7",
        ],
        &mut captured,
    );
    assert_success(&output, "propose an attachment");
    assert_eq!(proposed["status"], "proposed");
    assert_eq!(proposed["proposal"]["served_as"], "lab::beta");
    assert_eq!(proposed["proposal"]["proposed_by"], "ai-session-7");
    assert_eq!(
        proposed["proposal"]["instance_id"],
        beta.instance_id.as_str()
    );
    assert_eq!(
        proposed["proposal"]["target_instance_id"],
        alpha.instance_id.as_str()
    );
    let digest = proposed["proposal_sha256"].as_str().unwrap().to_owned();
    assert_eq!(digest.len(), 64);
    let (output, status) = attach(
        registry,
        &["status", "--project", beta.project_arg()],
        &mut captured,
    );
    assert_success(&output, "show the waiting proposal");
    assert_eq!(status["proposal_sha256"], digest.as_str());
    // The serving process looks several times in this second and must not act.
    std::thread::sleep(Duration::from_millis(1_000));
    assert_eq!(served_record(&beta), None, "a proposal attaches nothing");
    assert!(!prove(&beta).status.success());

    // An approval of something other than the waiting proposal is refused.
    let (output, _) = attach(
        registry,
        &[
            "approve",
            "--project",
            beta.project_arg(),
            "--expect",
            &"0".repeat(64),
            "--wait-ms",
            "500",
        ],
        &mut captured,
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not the one approved"));
    assert_eq!(served_record(&beta), None);

    // The operator approves the proposal read, and the process attaches it.
    let (output, report) = attach(
        registry,
        &[
            "approve",
            "--project",
            beta.project_arg(),
            "--expect",
            &digest,
        ],
        &mut captured,
    );
    assert_success(&output, "approve the attachment");
    assert_eq!(report["status"], "attached");
    assert_eq!(report["served_as"], "lab::beta");
    assert_eq!(report["url"], format!("http://{address}"));
    assert_eq!(report["process_id"], served.child.id());
    assert_eq!(report["instance_id"], beta.instance_id.as_str());
    let waited = report["waited_ms"].as_u64().unwrap();
    assert!(waited < 30_000, "attaching took {waited} ms");
    eprintln!(
        "attach waited_ms={waited} poll_interval_ms={}",
        report["poll_interval_ms"]
    );

    // The attached project has a record of its own, naming the one process.
    let record = served_record(&beta).expect("the attached project publishes its record");
    assert_eq!(record.url, format!("http://{address}"));
    assert_eq!(record.process_id, served.child.id());
    assert_eq!(record.served_as.as_deref(), Some("lab::beta"));
    // Both projects answer, each as itself, with its own credential.
    for installed in [&alpha, &beta] {
        let output = prove(installed);
        capture_output(&output, &mut captured);
        assert_success(&output, "prove a project of the shared process");
        let ready: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            ready["capabilities"]["instance"]["id"],
            installed.instance_id.as_str()
        );
    }
    // The proposal and its approval have done their work.
    let (_, status) = attach(
        registry,
        &["status", "--project", beta.project_arg()],
        &mut captured,
    );
    assert_eq!(status["status"], "none");
    assert!(!beta.project.join(".rrflow/attach-request.json").exists());
    assert!(!alpha.project.join(".rrflow/attach-pointer.json").exists());

    // A name the process already serves is refused, with the reason, and the
    // refused project is not served. A rejected proposal is removed.
    let (output, proposed) = attach(
        registry,
        &[
            "propose",
            "--project",
            gamma.project_arg(),
            "--to",
            alpha.project_arg(),
            "--as",
            "lab::beta",
            "--by",
            "operator",
        ],
        &mut captured,
    );
    assert_success(&output, "propose a name already served");
    let taken = proposed["proposal_sha256"].as_str().unwrap().to_owned();
    let (output, report) = attach(
        registry,
        &[
            "approve",
            "--project",
            gamma.project_arg(),
            "--expect",
            &taken,
        ],
        &mut captured,
    );
    assert!(!output.status.success());
    assert_eq!(report["status"], "refused");
    assert!(
        report["reason"]
            .as_str()
            .unwrap()
            .contains("lab::beta is already the project at"),
        "{report}"
    );
    assert_eq!(served_record(&gamma), None);
    assert!(!alpha.project.join(".rrflow/attach-pointer.json").exists());
    let (output, rejected) = attach(
        registry,
        &[
            "reject",
            "--project",
            gamma.project_arg(),
            "--expect",
            &taken,
        ],
        &mut captured,
    );
    assert_success(&output, "reject the refused proposal");
    assert_eq!(rejected["status"], "rejected");
    let (_, status) = attach(
        registry,
        &["status", "--project", gamma.project_arg()],
        &mut captured,
    );
    assert_eq!(status["status"], "none");

    // Asked for every project, one stop ends the process with them all.
    let (output, report) = stop(alpha.project_arg(), &["--every-project"], &mut captured);
    assert_success(&output, "stop the shared process");
    assert_eq!(report["status"], "stopped");
    served.finish_stopped(&mut captured);
    for installed in [&alpha, &beta, &gamma] {
        assert_eq!(served_record(installed), None);
    }
    for installed in [&alpha, &beta, &gamma] {
        let credential = RrdEngine::read_installed_api_key(&installed.project).unwrap();
        assert!(!String::from_utf8_lossy(&captured).contains(credential.credential()));
    }
}

/// A process that serves its one project without a name answers requests
/// that name no project, so it takes no second project.
#[test]
fn a_process_that_serves_one_unnamed_project_takes_no_attachment() {
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("state").join("instances");
    let registry = registry_path.to_str().unwrap();
    let mut captured = Vec::new();
    let alpha = plan_project(root.path(), "alpha");
    let beta = plan_project(root.path(), "beta");
    for installed in [&alpha, &beta] {
        let applied = apply(installed, registry, false);
        capture_output(&applied, &mut captured);
        assert_success(&applied, "install apply");
    }
    let (mut served, _) = RunningEngine::start_with(&alpha.project, &mut captured, |command| {
        command.env("RRFLOW_INSTANCE_REGISTRY", registry);
    });
    let (output, _) = namespace(registry, &["create", "lab"], &mut captured);
    assert_success(&output, "create a namespace");
    let (output, proposed) = attach(
        registry,
        &[
            "propose",
            "--project",
            beta.project_arg(),
            "--to",
            alpha.project_arg(),
            "--as",
            "lab::beta",
            "--by",
            "operator",
        ],
        &mut captured,
    );
    assert_success(&output, "propose");
    let digest = proposed["proposal_sha256"].as_str().unwrap();
    let (output, _) = attach(
        registry,
        &[
            "approve",
            "--project",
            beta.project_arg(),
            "--expect",
            digest,
            "--wait-ms",
            "500",
        ],
        &mut captured,
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("served without a name"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(RrdEngine::read_serving_record(&beta.project).unwrap(), None);
    assert!(!alpha.project.join(".rrflow/attach-pointer.json").exists());
    served.stop(&mut captured);
}

/// Install registers the instance, serve and a clean stop update it, and
/// `rrflow stop` ends a real `rrflow serve` the way an interrupt does, on
/// every platform.
#[test]
fn a_registered_instance_is_listed_served_and_stopped_cleanly() {
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("state").join("instances");
    let registry = registry_path.to_str().unwrap();
    let installed = plan_project(root.path(), "project");
    let project = installed.project_arg();
    let record_path = installed.project.join(".rrflow").join("serving.json");
    let stop_request_path = installed.project.join(".rrflow").join("stop-request.json");
    let mut captured = Vec::new();
    let mut credential = None;

    assert!(!registry_path.exists());
    let empty = listed(registry, &mut captured);
    assert_eq!(empty["registry_present"], false);
    assert_eq!(empty["instances"], serde_json::json!([]));

    // Install writes the registry.
    let applied = apply(&installed, registry, false);
    capture_output(&applied, &mut captured);
    assert_success(&applied, "install apply");
    assert!(
        String::from_utf8_lossy(&applied.stdout)
            .contains(&format!("instance registry: {}", registry_path.display())),
        "install must name the registry it wrote"
    );
    let listing = listed(registry, &mut captured);
    assert_eq!(listing["registry_present"], true);
    assert_eq!(listing["unreadable"], serde_json::json!([]));
    assert_eq!(listing["instances"].as_array().unwrap().len(), 1);
    let instance = &listing["instances"][0];
    assert_eq!(instance["instance_id"], installed.instance_id.as_str());
    assert_eq!(instance["project_root"], canonical(&installed.project));
    assert_eq!(instance["product_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(instance["project_present"], true);
    assert_eq!(instance["locator_present"], true);
    assert_eq!(instance["serving_published"], false);
    assert_eq!(instance["serving_record_present"], false);
    assert_eq!(instance["endpoint"], serde_json::Value::Null);
    assert_eq!(instance["problems"], serde_json::json!([]));

    // Stopping a project that is not served is an answer, not a failure.
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop when nothing is served");
    assert_eq!(report["status"], "not_serving");
    assert_eq!(report["instance_id"], installed.instance_id.as_str());
    assert!(!stop_request_path.exists());

    // Serve registers the published record; the variable names the registry.
    let (mut served, address) =
        RunningEngine::start_with(&installed.project, &mut captured, |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        });
    assert_eq!(
        served.announcement["projects"][0]["instance_registry"]["status"],
        "recorded"
    );
    let listing = listed(registry, &mut captured);
    let instance = &listing["instances"][0];
    assert_eq!(instance["serving_published"], true);
    assert_eq!(instance["serving_record_present"], true);
    assert_eq!(instance["endpoint"], format!("http://{address}"));
    assert_eq!(instance["process_id"], served.child.id());
    let human = invoke(&["--instance-registry", registry, "instances"]);
    capture_output(&human, &mut captured);
    assert_success(&human, "list instances for a person");
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains(&canonical(&installed.project)), "{human}");
    assert!(human.contains(&installed.instance_id), "{human}");
    assert!(human.contains(&format!("http://{address}")), "{human}");

    // A stop request ends the real server cleanly and waits until it has.
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop a served project");
    assert_eq!(report["status"], "stopped");
    assert_eq!(report["url"], format!("http://{address}"));
    assert_eq!(report["process_id"], served.child.id());
    assert_eq!(report["project_root"], canonical(&installed.project));
    assert!(
        !record_path.exists(),
        "a stopped server withdraws its serving record"
    );
    assert!(!stop_request_path.exists(), "the request is acknowledged");
    served.finish_stopped(&mut captured);
    let listing = listed(registry, &mut captured);
    let instance = &listing["instances"][0];
    assert_eq!(instance["serving_published"], false);
    assert_eq!(instance["serving_record_present"], false);
    assert_eq!(instance["endpoint"], serde_json::Value::Null);
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop after the server has stopped");
    assert_eq!(report["status"], "not_serving");

    // A server interrupted on its own closes its record with nothing asking,
    // and a stop that arrives afterwards finds nothing to stop.
    let (mut interrupted, _) =
        RunningEngine::start_with(&installed.project, &mut captured, |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        });
    interrupted.stop(&mut captured);
    assert!(!record_path.exists());
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop after an interrupted server");
    assert_eq!(report["status"], "not_serving");

    // The engram is free again. A killed server never withdraws its record:
    // the stop is refused within its limit, and the record stays a candidate
    // that only `rrflow ready` can prove. The request stays as well. It names
    // the killed server's record, so it can stop nothing else.
    let (mut killed, replacement) =
        RunningEngine::start_with(&installed.project, &mut captured, |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        });
    killed.terminate(&mut captured);
    assert!(record_path.exists());
    let (output, report) = stop(
        project,
        &["--wait-ms", "400", "--poll-interval-ms", "20"],
        &mut captured,
    );
    assert!(
        !output.status.success(),
        "a dead server acknowledged a stop"
    );
    assert_eq!(report["status"], "timed_out");
    assert_eq!(report["wait_limit_ms"], 400);
    assert!(stop_request_path.exists(), "a request is never taken back");
    let listing = listed(registry, &mut captured);
    let instance = &listing["instances"][0];
    assert_eq!(instance["serving_record_present"], true);
    assert_eq!(instance["endpoint"], format!("http://{replacement}"));

    // Replaying the install beside the record a killed server left succeeds,
    // and the registry keeps saying what the project shows.
    let replayed = apply(&installed, registry, true);
    capture_output(&replayed, &mut captured);
    assert_success(&replayed, "install replay beside a killed server's record");
    let result: serde_json::Value = serde_json::from_slice(&replayed.stdout).unwrap();
    assert_eq!(result["idempotent_replay"], true);
    assert_eq!(result["instance_registry"]["status"], "recorded");
    let listing = listed(registry, &mut captured);
    assert_eq!(listing["instances"][0]["serving_published"], true);

    // A stop still waiting on the killed server when another one starts is
    // told that the project is served again. It is never told that its stop
    // finished, and it does not stop the new server. The request left above
    // is discarded first, so that this stop's own publication can be seen.
    std::fs::remove_file(&stop_request_path).unwrap();
    let mut waiting = product_command();
    waiting.args([
        "--json",
        "stop",
        "--project",
        project,
        "--wait-ms",
        "120000",
    ]);
    let mut waiting =
        process::Process::start(&mut waiting, Duration::from_secs(180), OUTPUT_LIMIT, None)
            .expect("start a stop that waits on the killed server");
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !stop_request_path.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "the waiting stop never published its request"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let (mut successor, successor_address) =
        RunningEngine::start_with(&installed.project, &mut captured, |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        });
    let output = waiting.finish().expect("reap the waiting stop");
    capture_output(&output, &mut captured);
    assert!(
        !output.status.success(),
        "a stop reported success while the project is served"
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "replaced");
    assert_eq!(report["url"], format!("http://{replacement}"));
    assert_eq!(
        report["replaced_by_url"],
        format!("http://{successor_address}")
    );
    assert_eq!(report["replaced_by_process_id"], successor.child.id());
    assert!(successor.child.running(), "the new server was not stopped");
    assert!(
        !stop_request_path.exists(),
        "a new server discards a request left for the one before it"
    );
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop the successor");
    assert_eq!(report["status"], "stopped");
    successor.finish_stopped(&mut captured);
    assert!(!record_path.exists());

    credential.replace(RrdEngine::read_installed_api_key(&installed.project).unwrap());

    // A removed project stays listed and is reported as missing.
    std::fs::remove_dir_all(&installed.project).unwrap();
    let listing = listed(registry, &mut captured);
    assert_eq!(listing["instances"].as_array().unwrap().len(), 1);
    let instance = &listing["instances"][0];
    assert_eq!(instance["instance_id"], installed.instance_id.as_str());
    assert_eq!(instance["project_present"], false);
    assert_eq!(
        instance["problems"],
        serde_json::json!(["the project folder no longer exists"])
    );

    let registered =
        std::fs::read_to_string(entry_file(&registry_path, &installed.instance_id)).unwrap();
    let credential = credential.unwrap();
    for (surface, text) in [
        ("command output", String::from_utf8_lossy(&captured)),
        ("the registry entry", registered.as_str().into()),
    ] {
        assert!(
            !text.contains(credential.credential()),
            "{surface} holds the installed credential"
        );
    }
}

/// The registry is a candidate list: when it cannot be written, install and
/// serve still succeed and say why it was not updated.
#[test]
fn install_and_serve_succeed_and_say_why_when_the_registry_cannot_be_written() {
    let root = tempfile::tempdir().unwrap();
    let blocker = root.path().join("not-a-directory");
    std::fs::write(&blocker, b"a file where a directory is needed").unwrap();
    let registry_path = blocker.join("instances");
    let registry = registry_path.to_str().unwrap();
    let installed = plan_project(root.path(), "project");
    let mut captured = Vec::new();

    let applied = apply(&installed, registry, false);
    capture_output(&applied, &mut captured);
    assert_success(&applied, "install apply without a writable registry");
    let text = String::from_utf8_lossy(&applied.stdout);
    assert!(text.contains("RRFlow installed:"), "{text}");
    assert!(text.contains("instance registry: not updated"), "{text}");

    // The JSON answer is the installation result with the registry outcome
    // beside it, where a client reads it; nothing is left for stderr to say.
    let replayed = apply(&installed, registry, true);
    capture_output(&replayed, &mut captured);
    assert_success(&replayed, "install replay without a writable registry");
    let result: serde_json::Value = serde_json::from_slice(&replayed.stdout).unwrap();
    assert_eq!(result["idempotent_replay"], true);
    assert_eq!(result["plan_sha256"], installed.plan_sha256.as_str());
    assert_eq!(result["instance_registry"]["status"], "not_updated");
    assert!(!result["instance_registry"]["reason"]
        .as_str()
        .unwrap()
        .is_empty());
    assert_eq!(String::from_utf8_lossy(&replayed.stderr), "");

    let (mut served, _) = RunningEngine::start_with(&installed.project, &mut captured, |command| {
        command.env("RRFLOW_INSTANCE_REGISTRY", registry);
    });
    let update = &served.announcement["projects"][0]["instance_registry"];
    assert_eq!(update["status"], "not_updated");
    assert!(!update["reason"].as_str().unwrap().is_empty());
    let (output, report) = stop(installed.project_arg(), &[], &mut captured);
    assert_success(&output, "stop without a writable registry");
    assert_eq!(report["status"], "stopped");
    served.finish_stopped(&mut captured);

    let unreadable = invoke(&["--json", "--instance-registry", registry, "instances"]);
    assert!(
        !unreadable.status.success(),
        "an unreadable registry listed"
    );
    assert!(String::from_utf8_lossy(&unreadable.stderr).starts_with("error: "));
    assert_eq!(
        std::fs::read(&blocker).unwrap(),
        b"a file where a directory is needed"
    );
}

/// A registry lock some other process holds and never releases must not
/// hang install, serve, stop or the listing: each gives up at the lock wait,
/// succeeds, and says why the registry was not updated. Two processes that
/// wait for the lock to replace one entry each leave it whole.
#[test]
fn a_held_registry_lock_never_hangs_install_serve_stop_or_the_listing() {
    // Long enough that a waiting writer is still waiting when the test lets
    // the lock go; short enough that a writer meant to give up does.
    const WAITING: &str = "120000";
    const GIVING_UP: &str = "150";
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("instances");
    let registry = registry_path.to_str().unwrap();
    let installed = plan_project(root.path(), "project");
    let project = installed.project_arg();
    let mut captured = Vec::new();
    let applied = apply(&installed, registry, true);
    capture_output(&applied, &mut captured);
    assert_success(&applied, "install apply");
    let result: serde_json::Value = serde_json::from_slice(&applied.stdout).unwrap();
    assert_eq!(result["instance_registry"]["status"], "recorded");
    assert_eq!(
        result["instance_registry"]["registry_root"],
        registry_path.to_str().unwrap()
    );
    let busy = |update: &serde_json::Value| {
        assert_eq!(update["status"], "not_updated", "{update}");
        let reason = update["reason"].as_str().unwrap();
        assert!(
            reason.contains("busy") && reason.contains("--instance-registry-lock-wait-ms"),
            "{reason}"
        );
    };
    let serve_with = |lock_wait: &'static str, captured: &mut Vec<u8>| {
        RunningEngine::start_with(&installed.project, captured, |command| {
            command
                .env("RRFLOW_INSTANCE_REGISTRY", registry)
                .env("RRFLOW_INSTANCE_REGISTRY_LOCK_WAIT_MS", lock_wait);
        })
    };
    let replay_args = |lock_wait: &'static str| {
        let mut args = vec!["--json", "--instance-registry-lock-wait-ms", lock_wait];
        args.extend(installed.apply_args(registry));
        args.push(&installed.plan_sha256);
        args
    };
    // A lock is held through a handle of its own, as another process holds it.
    let hold = || {
        let held = std::fs::File::open(registry_path.join(".lock")).unwrap();
        held.lock().unwrap();
        held
    };

    // A server registers while the lock is free and finds it held when it
    // closes. The stop is confirmed as soon as the serving record is
    // withdrawn: the registry never delays it.
    let (mut waiting_server, _) = serve_with(WAITING, &mut captured);
    assert_eq!(
        waiting_server.announcement["projects"][0]["instance_registry"]["status"],
        "recorded"
    );
    let held = hold();
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop while the registry lock is held");
    assert_eq!(report["status"], "stopped");

    // Install gives up at its bound, as JSON and for a person.
    let args = replay_args(GIVING_UP);
    let replayed = invoke(&args);
    capture_output(&replayed, &mut captured);
    assert_success(&replayed, "install replay while the registry lock is held");
    let result: serde_json::Value = serde_json::from_slice(&replayed.stdout).unwrap();
    assert_eq!(result["idempotent_replay"], true);
    busy(&result["instance_registry"]);
    let replayed = invoke(&args[1..]);
    capture_output(&replayed, &mut captured);
    assert_success(&replayed, "install replay for a person");
    let text = String::from_utf8_lossy(&replayed.stdout).into_owned();
    assert!(
        text.contains("instance registry: not updated") && text.contains("busy"),
        "{text}"
    );

    // The listing reads without the lock and says so.
    let output = invoke(&[
        "--json",
        "--instance-registry",
        registry,
        "--instance-registry-lock-wait-ms",
        GIVING_UP,
        "instances",
    ]);
    capture_output(&output, &mut captured);
    assert_success(&output, "list instances while the registry lock is held");
    let listing: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        listing["read_without_lock"]
            .as_str()
            .is_some_and(|reason| reason.contains("lock")),
        "{listing}"
    );
    assert_eq!(listing["unreadable"], serde_json::json!([]));
    assert_eq!(listing["instances"].as_array().unwrap().len(), 1);
    assert_eq!(
        listing["instances"][0]["serving_published"], true,
        "the closed server has not been able to write its entry yet"
    );

    // Two processes now wait for the lock to replace the one entry: the
    // closed server, and an installer replaying the plan. Neither can finish
    // while the lock is held, and each leaves a whole entry once it is free.
    let args = replay_args(WAITING);
    let mut waiting_installer = product_command();
    waiting_installer.args(&args);
    let mut waiting_installer = process::Process::start(
        &mut waiting_installer,
        Duration::from_secs(180),
        OUTPUT_LIMIT,
        None,
    )
    .expect("start an installer that waits for the registry lock");
    assert!(waiting_server.child.running() && waiting_installer.running());
    std::fs::File::unlock(&held).unwrap();
    let output = waiting_installer
        .finish()
        .expect("reap the waiting installer");
    capture_output(&output, &mut captured);
    assert_success(&output, "an installer that waited for the registry lock");
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["instance_registry"]["status"], "recorded");
    let output = waiting_server
        .child
        .finish()
        .expect("capture the server that waited for the registry lock");
    waiting_server.finished = true;
    capture_output(&output, &mut captured);
    assert_success(&output, "a server that waited for the registry lock");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "a registry it could write is not a warning"
    );
    let listing = listed(registry, &mut captured);
    assert_eq!(listing["read_without_lock"], serde_json::Value::Null);
    assert_eq!(listing["unreadable"], serde_json::json!([]));
    assert_eq!(listing["instances"].as_array().unwrap().len(), 1);
    assert_eq!(
        listing["instances"][0]["serving_published"], false,
        "both writers wrote what the project showed when their turn came"
    );
    let entry: serde_json::Value = serde_json::from_slice(
        &std::fs::read(entry_file(&registry_path, &installed.instance_id)).unwrap(),
    )
    .unwrap();
    assert_eq!(entry["project_root"], canonical(&installed.project));

    // A closing server that gives up at its bound still exits cleanly and
    // says what it skipped.
    let (mut closing, _) = serve_with(GIVING_UP, &mut captured);
    assert_eq!(
        closing.announcement["projects"][0]["instance_registry"]["status"],
        "recorded"
    );
    let held = hold();
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop a server whose registry stays locked");
    assert_eq!(report["status"], "stopped");
    let output = closing
        .child
        .finish()
        .expect("capture the stopped rrflow service");
    closing.finished = true;
    capture_output(&output, &mut captured);
    assert_success(&output, "serve closing while the registry lock is held");
    let warning = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        warning.contains("warning: instance registry: not updated") && warning.contains("busy"),
        "{warning}"
    );

    // A server that cannot register at all announces, accepts connections
    // and stops, with the lock held throughout.
    let (mut unregistered, address) = serve_with(GIVING_UP, &mut captured);
    busy(&unregistered.announcement["projects"][0]["instance_registry"]);
    assert!(
        answers_http(&address),
        "a server that could not register answers nothing"
    );
    let (output, report) = stop(project, &[], &mut captured);
    assert_success(&output, "stop a server that could not register");
    assert_eq!(report["status"], "stopped");
    unregistered.finish_stopped(&mut captured);

    // Once the holder lets go the registry is written again.
    std::fs::File::unlock(&held).unwrap();
    let replayed = apply(&installed, registry, true);
    assert_success(&replayed, "install replay after the lock is released");
    let result: serde_json::Value = serde_json::from_slice(&replayed.stdout).unwrap();
    assert_eq!(result["instance_registry"]["status"], "recorded");
    let listing = listed(registry, &mut captured);
    assert_eq!(listing["read_without_lock"], serde_json::Value::Null);
    assert_eq!(listing["instances"][0]["serving_published"], false);
}

/// Several installers writing one registry at once each leave a whole entry.
#[test]
fn concurrent_installs_register_every_instance_in_one_registry() {
    const INSTALLERS: usize = 4;
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("instances");
    let registry = registry_path.to_str().unwrap();
    let planned: Vec<Installed> = (0..INSTALLERS)
        .map(|index| plan_project(root.path(), &format!("project-{index}")))
        .collect();

    let mut running: Vec<process::Process> = planned
        .iter()
        .map(|installed| {
            let mut command = product_command();
            command
                .args(installed.apply_args(registry))
                .arg(&installed.plan_sha256);
            process::Process::start(&mut command, Duration::from_secs(120), OUTPUT_LIMIT, None)
                .expect("start a concurrent installer")
        })
        .collect();
    let mut captured = Vec::new();
    for process in &mut running {
        let output = process.finish().expect("reap a concurrent installer");
        capture_output(&output, &mut captured);
        assert_success(&output, "concurrent install apply");
        assert!(
            String::from_utf8_lossy(&output.stdout)
                .contains(&format!("instance registry: {}", registry_path.display())),
            "every concurrent installer recorded its instance"
        );
    }

    let listing = listed(registry, &mut captured);
    assert_eq!(listing["unreadable"], serde_json::json!([]));
    assert_eq!(listing["read_without_lock"], serde_json::Value::Null);
    let mut registered: Vec<(String, String)> = listing["instances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|instance| {
            assert_eq!(instance["locator_present"], true);
            assert_eq!(instance["problems"], serde_json::json!([]));
            (
                instance["instance_id"].as_str().unwrap().to_owned(),
                instance["project_root"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    registered.sort();
    let mut expected: Vec<(String, String)> = planned
        .iter()
        .map(|installed| (installed.instance_id.clone(), canonical(&installed.project)))
        .collect();
    expected.sort();
    assert_eq!(registered, expected);
    let mut names: Vec<String> = std::fs::read_dir(&registry_path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names.len(),
        INSTALLERS + 1,
        "one entry for each instance and the lock, and no file left pending: {names:?}"
    );
}

pub(super) fn namespace(
    registry: &str,
    args: &[&str],
    captured: &mut Vec<u8>,
) -> (Output, serde_json::Value) {
    let mut all = vec!["--json", "--instance-registry", registry, "namespace"];
    all.extend_from_slice(args);
    let output = invoke(&all);
    capture_output(&output, captured);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(serde_json::Value::Null);
    (output, report)
}

/// A namespace exists because the operator created it. Projects are kept in
/// it, served under it, and moved out of it before it can be dropped.
#[test]
fn a_namespace_is_created_listed_served_and_dropped_only_when_empty() {
    let root = tempfile::tempdir().unwrap();
    let registry_path = root.path().join("state").join("instances");
    let registry = registry_path.to_str().unwrap();
    let mut captured = Vec::new();
    let alpha = plan_project(root.path(), "alpha");
    let beta = plan_project(root.path(), "beta");
    for installed in [&alpha, &beta] {
        let applied = apply(installed, registry, false);
        capture_output(&applied, &mut captured);
        assert_success(&applied, "install apply");
    }
    let mut run = |args: &[&str]| {
        let (output, report) = namespace(registry, args, &mut captured);
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.success(), report, stderr)
    };
    let listed = |report: &serde_json::Value| -> Vec<(String, Vec<String>)> {
        report["namespaces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|namespace| {
                let projects = namespace["projects"].as_array().unwrap();
                (
                    namespace["name"].as_str().unwrap().to_owned(),
                    projects
                        .iter()
                        .map(|project| project["served_as"].as_str().unwrap().to_owned())
                        .collect(),
                )
            })
            .collect()
    };

    // Nothing exists until it is created, and listing creates nothing.
    assert_eq!(listed(&run(&["list"]).1), []);
    let place = |project: &Installed, name: &str| -> [String; 5] {
        ["place", "--project", project.project_arg(), "--as", name].map(str::to_owned)
    };
    let (done, _, why) = run(&place(&alpha, "work::alpha").each_ref().map(String::as_str));
    assert!(
        !done && why.contains("namespace work does not exist"),
        "{why}"
    );
    let refused = invoke(&[
        "--instance-registry",
        registry,
        "serve",
        "--project",
        &format!("work::alpha={}", alpha.project_arg()),
        "--bind",
        "127.0.0.1:0",
    ]);
    assert!(
        !refused.status.success(),
        "an unknown namespace is not served"
    );
    assert!(String::from_utf8_lossy(&refused.stderr).contains("namespace work does not exist"));
    assert_eq!(
        RrdEngine::read_serving_record(&alpha.project).unwrap(),
        None
    );

    for name in ["work", "home"] {
        assert!(run(&["create", name]).0);
    }
    assert!(run(&["create", "work"]).2.contains("already exists"));
    assert!(!run(&["create", "Not A Name"]).0);
    // Empty namespaces are kept and listed, in name order.
    assert_eq!(
        listed(&run(&["list"]).1),
        [("home".into(), vec![]), ("work".into(), vec![])]
    );

    // Serving a project keeps it where it is served.
    let mut engine_output = Vec::new();
    let (mut served, address) = RunningEngine::start_named(
        &[("work::alpha", &alpha.project)],
        &mut engine_output,
        |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        },
    );
    assert!(run(&place(&beta, "work::beta").each_ref().map(String::as_str)).0);
    let (_, report, _) = run(&["list"]);
    assert_eq!(
        listed(&report),
        [
            ("home".into(), vec![]),
            (
                "work".into(),
                vec!["work::alpha".into(), "work::beta".into()]
            )
        ]
    );
    let projects = &report["namespaces"][1]["projects"];
    assert_eq!(projects[0]["endpoint"], format!("http://{address}"));
    assert_eq!(projects[0]["process_id"], served.child.id());
    assert_eq!(projects[1]["endpoint"], serde_json::Value::Null);

    // A name is one project's, a served project does not move, and a
    // namespace that holds a project is not dropped.
    let (done, _, why) = run(&place(&beta, "work::alpha").each_ref().map(String::as_str));
    assert!(!done && why.contains("already the project at"), "{why}");
    let (done, _, why) = run(&place(&alpha, "home::alpha").each_ref().map(String::as_str));
    assert!(
        !done && why.contains("being served as work::alpha"),
        "{why}"
    );
    let (done, _, why) = run(&["drop", "work"]);
    assert!(!done && why.contains("holds work::alpha"), "{why}");

    let mut stopped = Vec::new();
    let (output, _) = stop(alpha.project_arg(), &[], &mut stopped);
    assert_success(&output, "stop the served project");
    served.finish_stopped(&mut stopped);

    // Stopped, it moves; a project whose folder is gone can still be released.
    assert!(run(&place(&alpha, "home::alpha").each_ref().map(String::as_str)).0);
    let gone = canonical(&beta.project);
    std::fs::remove_dir_all(&beta.project).unwrap();
    let (_, report, _) = run(&["list"]);
    assert_eq!(
        report["namespaces"][1]["projects"][0]["project_present"],
        false
    );
    let (done, report, _) = run(&["release", "--project", &gone]);
    assert!(done);
    assert_eq!(report["served_as"], "work::beta");
    assert!(run(&["drop", "work"]).0);
    assert!(run(&["drop", "work"]).2.contains("does not exist"));
    assert_eq!(
        listed(&run(&["list"]).1),
        [("home".into(), vec!["home::alpha".into()])]
    );
    // Nothing of the project went with the namespace it left.
    assert!(alpha.project.join(".rrflow/config.toml").is_file());

    // The record is authority: one that is damaged is an error, not an empty
    // list, and it is not written over.
    let record = registry_path.join(".namespaces.json");
    std::fs::write(&record, "{").unwrap();
    assert!(run(&["list"]).2.contains("malformed"));
    assert!(!run(&["create", "other"]).0);
    assert_eq!(std::fs::read_to_string(&record).unwrap(), "{");
}
