//! `rrflow upgrade`: bind an installed project to this executable.
//!
//! An installation accepts only the executable that created it. After RRFlow
//! is updated, this is how a project and everything it holds goes on with the
//! new one: a plan that changes nothing, then an apply that needs its digest.

use super::*;
use crate::command::UpgradeAction;
use rrd_engine::UpgradePlan;

pub(super) fn upgrade(action: &UpgradeAction, json: bool) -> Result<Execution, BoxError> {
    match action {
        UpgradeAction::Plan {
            project,
            test_distribution_executable,
        } => {
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let plan = RrdEngine::plan_upgrade(project, &executable)?;
            // Like every plan, the exact document `upgrade apply` accepts.
            Ok(serde_json::to_string_pretty(&plan)?.into())
        }
        UpgradeAction::Apply {
            project,
            plan,
            expect,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let plan: UpgradePlan = serde_json::from_slice(&read_plan_file(plan)?)?;
            let receipt = RrdEngine::apply_upgrade(
                project,
                &executable,
                &plan,
                expect,
                wall_clock_millis()?,
            )?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "project.upgrade",
                plan_sha256 = %receipt.plan_sha256,
                instance_id = %receipt.target.instance_id,
                revision = receipt.binding.revision,
                resumed = receipt.resumed,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            let human = format!(
                "RRFlow project upgraded: it now accepts executable {} (binding {}); its data is unchanged",
                &receipt.binding.executable_sha256[..12],
                receipt.binding.revision
            );
            Ok(render(&receipt, json, human)?.into())
        }
    }
}
