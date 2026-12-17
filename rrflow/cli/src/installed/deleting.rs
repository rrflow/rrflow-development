//! `rrflow delete`: a stopped project's data, deleted for good.

use super::*;
use crate::command::DeleteAction;
use rrd_engine::ProjectDeletionPlan;

pub(super) fn delete(
    action: &DeleteAction,
    json: bool,
    registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    let registry = resolve_registry(registry)?;
    match action {
        DeleteAction::Plan {
            project,
            with_backups,
        } => {
            let name = registry.project_name(project)?;
            let plan = RrdEngine::plan_project_deletion(project, &name, *with_backups)?;
            // Like every plan, the exact document `delete apply` accepts.
            Ok(serde_json::to_string_pretty(&plan)?.into())
        }
        DeleteAction::Apply {
            project,
            plan,
            expect,
            name,
        } => {
            let started = Instant::now();
            let plan: ProjectDeletionPlan = serde_json::from_slice(&read_plan_file(plan)?)?;
            let receipt = RrdEngine::apply_project_deletion(project, &plan, expect, name)?;
            // After the data: a project that is still there must stay listed.
            registry.forget_project(&receipt.project_root, &receipt.target.instance_id)?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "project.delete",
                plan_sha256 = %receipt.plan_sha256,
                instance_id = %receipt.target.instance_id,
                files = receipt.files,
                bytes = receipt.bytes,
                resumed = receipt.resumed,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            let mut human = format!(
                "RRFlow project {} deleted: {} files, {} bytes",
                receipt.name, receipt.files, receipt.bytes
            );
            for kept in &receipt.kept {
                human.push_str(&format!("\nkept {}: {}", kept.relative_path, kept.reason));
            }
            Ok(render(&receipt, json, human)?.into())
        }
    }
}
