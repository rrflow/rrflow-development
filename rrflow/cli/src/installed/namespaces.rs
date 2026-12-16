//! `rrflow namespace`: create, list and drop namespaces, and keep projects in
//! them. The local operator's own record, in the instance registry.

use super::*;
use crate::command::NamespaceAction;
use rrd_engine::StoreAddress;

#[derive(Debug, Serialize)]
struct NamespaceReport {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    namespace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    served_as: Option<String>,
}

pub(super) fn parse_name(name: &str) -> Result<StoreAddress, BoxError> {
    name.split_once("::")
        .and_then(|(namespace, name)| StoreAddress::new(namespace, name).ok())
        .ok_or_else(|| {
            "--as is NAMESPACE::PROJECT, each 1 to 64 bytes of lowercase letters, digits, '-' and '_'"
                .into()
        })
}

pub(super) fn namespace(
    action: &NamespaceAction,
    json: bool,
    registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    let registry = resolve_registry(registry)?;
    let (report, human) = match action {
        NamespaceAction::List => {
            let namespaces = registry.namespaces()?;
            let mut human = format!("RRFlow namespaces: {}", namespaces.len());
            for namespace in &namespaces {
                human.push_str(&format!("\n{}", namespace.name));
                for project in &namespace.projects {
                    let state = match (&project.endpoint, project.project_present) {
                        (Some(endpoint), _) => format!("recorded at {endpoint}"),
                        (None, true) => "not serving".into(),
                        (None, false) => "folder missing".into(),
                    };
                    human.push_str(&format!(
                        "\n  {}  {}  {state}",
                        project.served_as, project.project_root
                    ));
                }
            }
            let report = serde_json::json!({ "namespaces": namespaces });
            return Ok(render(&report, json, human)?.into());
        }
        NamespaceAction::Create { name } => {
            registry.create_namespace(name, wall_clock_millis()?)?;
            (
                NamespaceReport {
                    status: "created",
                    namespace: Some(name.clone()),
                    served_as: None,
                },
                format!("RRFlow namespace {name} created"),
            )
        }
        NamespaceAction::Drop { name } => {
            registry.drop_namespace(name)?;
            (
                NamespaceReport {
                    status: "dropped",
                    namespace: Some(name.clone()),
                    served_as: None,
                },
                format!("RRFlow namespace {name} dropped; no project was changed"),
            )
        }
        NamespaceAction::Place { project, served_as } => {
            let placed = registry.place_project(project, &parse_name(served_as)?)?;
            (
                NamespaceReport {
                    status: "placed",
                    namespace: Some(placed.address.namespace().to_owned()),
                    served_as: Some(placed.address.to_string()),
                },
                format!("{} is kept as {}", placed.project_root, placed.address),
            )
        }
        NamespaceAction::Release { project } => {
            let had = registry.release_project(project)?;
            let human = match &had {
                Some(address) => format!("released from {address}; the project is unchanged"),
                None => "this project is in no namespace".into(),
            };
            (
                NamespaceReport {
                    status: if had.is_some() { "released" } else { "none" },
                    namespace: None,
                    served_as: had.map(|address| address.to_string()),
                },
                human,
            )
        }
    };
    Ok(render(&report, json, human)?.into())
}
