//! `rrflow delete`, against the real executable.

use super::instances::{answers_http, apply, listed, namespace, plan_project, stop};
use super::*;

#[test]
fn a_stopped_project_is_deleted_by_its_plan_and_name_while_its_neighbour_is_served() {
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
    let (created, _) = namespace(registry, &["create", "work"], &mut captured);
    assert_success(&created, "create a namespace");
    let mut engine_output = Vec::new();
    let (mut served, address) = RunningEngine::start_named(
        &[
            ("work::alpha", &alpha.project),
            ("work::beta", &beta.project),
        ],
        &mut engine_output,
        |command| {
            command.env("RRFLOW_INSTANCE_REGISTRY", registry);
        },
    );
    let mut delete = |args: &[&str]| {
        let mut command = vec!["--json", "--instance-registry", registry, "delete"];
        command.extend_from_slice(args);
        let output = invoke(&command);
        capture_output(&output, &mut captured);
        let why = String::from_utf8_lossy(&output.stderr).into_owned();
        (output, why)
    };

    // A project that runs is not deleted, nor even planned.
    let (refused, why) = delete(&["plan", "--project", alpha.project_arg()]);
    assert!(
        !refused.status.success() && why.contains("running"),
        "{why}"
    );

    let mut stopped = Vec::new();
    let (output, _) = stop(alpha.project_arg(), &[], &mut stopped);
    assert_success(&output, "stop one project");
    let (planned, why) = delete(&["plan", "--project", alpha.project_arg()]);
    assert!(planned.status.success(), "{why}");
    let plan: serde_json::Value = serde_json::from_slice(&planned.stdout).unwrap();
    assert_eq!(plan["name"], "work::alpha");
    let plan_file = root.path().join("delete-alpha.json");
    std::fs::write(&plan_file, &planned.stdout).unwrap();
    let digest = plan["plan_sha256"].as_str().unwrap();
    let apply_as = |name| {
        [
            "apply",
            "--project",
            alpha.project_arg(),
            "--plan",
            plan_file.to_str().unwrap(),
            "--expect",
            digest,
            "--name",
            name,
        ]
    };
    let (refused, why) = delete(&apply_as("alpha"));
    assert!(
        !refused.status.success() && why.contains("work::alpha"),
        "{why}"
    );
    assert!(alpha.project.join(".rrflow/config.toml").is_file());

    let (deleted, why) = delete(&apply_as("work::alpha"));
    assert!(deleted.status.success(), "{why}");
    assert!(!alpha.project.join(".rrflow").exists());
    assert_eq!(
        std::fs::read_to_string(alpha.project.join("README.md")).unwrap(),
        "alpha\n"
    );

    // The engine's own records no longer name it; its neighbour still answers.
    let (_, report) = namespace(registry, &["list"], &mut captured);
    let projects = report["namespaces"][0]["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["served_as"], "work::beta");
    let listing = listed(registry, &mut captured);
    let instances = listing["instances"].as_array().unwrap();
    assert_eq!(instances.len(), 1);
    assert_eq!(instances[0]["instance_id"], beta.instance_id.as_str());
    assert!(answers_http(&address));
    let record = RrdEngine::read_serving_record(&beta.project)
        .unwrap()
        .expect("the neighbour is still served");
    assert_eq!(record.process_id, served.child.id());

    let (output, _) = stop(beta.project_arg(), &[], &mut stopped);
    assert_success(&output, "stop the neighbour");
    served.finish_stopped(&mut stopped);
}
