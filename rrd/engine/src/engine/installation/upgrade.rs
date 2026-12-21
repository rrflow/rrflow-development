//! Which engine executable an installation accepts, and how that changes.
//!
//! An installation seals the digest of the executable and of the install
//! profile that created it, and refuses any other. An upgrade is the one
//! deliberate way to change that: a plan says which executable and profile the
//! installation would accept afterwards and changes nothing; applying it
//! needs the plan's digest. The installation's own plan, locator, credential
//! and data are untouched. What is added is one binding, kept in the store
//! with its history and beside the locator for the steps that run without
//! opening the store.
//!
//! An upgrade moves no data. It is refused unless this executable initialises
//! storage and bootstraps a project exactly as the one that installed it.

use super::*;
use rrflow_kv::is_database_held;

/// The binding in the store: the authority.
pub(in super::super) const BINDING_KEY: &str = "server/state/install/executable-binding";
/// Its copy beside the locator, for a repair or a restore that cannot open
/// the store.
const BINDING_FILE: &str = ".rrflow/binding.json";
const BINDING_FORMAT: u16 = 1;
const PLAN_FORMAT: u16 = 1;
const MAX_BINDING_BYTES: u64 = 16 * 1024;

/// The executable and profile an installation accepts after an upgrade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutableBinding {
    pub format_version: u16,
    /// The installation this binding belongs to.
    pub plan_sha256: String,
    /// 1 for the first upgrade of an installation, rising by one.
    pub revision: u64,
    pub executable_sha256: String,
    pub profile_sha256: String,
    pub previous_executable_sha256: String,
    pub previous_profile_sha256: String,
    pub bound_at_unix_ms: u64,
    pub binding_sha256: String,
}

impl ExecutableBinding {
    fn calculated_sha256(&self) -> Result<String> {
        json_sha256(&(
            "rrflow-executable-binding-v1",
            self.format_version,
            &self.plan_sha256,
            self.revision,
            &self.executable_sha256,
            &self.profile_sha256,
            &self.previous_executable_sha256,
            &self.previous_profile_sha256,
            self.bound_at_unix_ms,
        ))
    }

    pub(in super::super) fn validate(&self) -> Result<()> {
        if self.format_version != BINDING_FORMAT
            || self.revision == 0
            || ![
                &self.plan_sha256,
                &self.executable_sha256,
                &self.profile_sha256,
                &self.previous_executable_sha256,
                &self.previous_profile_sha256,
            ]
            .into_iter()
            .all(|digest| is_sha256(digest))
            || self.binding_sha256 != self.calculated_sha256()?
        {
            return Err(ServiceError::Contract(
                "executable binding is inconsistent or corrupt".into(),
            ));
        }
        Ok(())
    }
}

/// What an installation accepts now: what installed it, or its last upgrade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct Accepted {
    pub(in super::super) executable_sha256: String,
    pub(in super::super) profile_sha256: String,
    pub(in super::super) revision: u64,
}

impl Accepted {
    /// From the locator and the binding that belongs to the same installation.
    pub(in super::super) fn of(
        locator: &ProjectLocator,
        binding: Option<&ExecutableBinding>,
    ) -> Result<Self> {
        match binding {
            Some(binding) => {
                binding.validate()?;
                if binding.plan_sha256 != locator.plan_sha256 {
                    return Err(ServiceError::ProjectBindingMismatch);
                }
                Ok(Self {
                    executable_sha256: binding.executable_sha256.clone(),
                    profile_sha256: binding.profile_sha256.clone(),
                    revision: binding.revision,
                })
            }
            None => Ok(Self {
                executable_sha256: locator.executable_sha256.clone(),
                profile_sha256: locator.profile_sha256.clone(),
                revision: 0,
            }),
        }
    }

    /// From the locator and the binding's copy beside it, without the store.
    /// A copy left by another installation in the same folder is not this
    /// installation's and is not read as one.
    pub(in super::super) fn without_store(
        project: &EngramFilesystem,
        locator: &ProjectLocator,
    ) -> Result<Self> {
        let binding =
            match read_private_anchored(&project.managed(BINDING_FILE)?, MAX_BINDING_BYTES) {
                Ok(bytes) => Some(decode_json::<ExecutableBinding>(
                    &bytes,
                    "executable binding",
                )?),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(ServiceError::Storage(error.to_string())),
            };
        Self::of(
            locator,
            binding
                .as_ref()
                .filter(|binding| binding.plan_sha256 == locator.plan_sha256),
        )
    }

    /// Whether this executable and this profile are the accepted ones.
    pub(in super::super) fn require(
        &self,
        executable_sha256: &str,
        profile_sha256: &str,
    ) -> Result<()> {
        if self.executable_sha256 != executable_sha256 || self.profile_sha256 != profile_sha256 {
            return Err(ServiceError::ProjectBindingMismatch);
        }
        Ok(())
    }
}

/// What an upgrade would change. Nothing else of the installation changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradePlan {
    pub format_version: u16,
    pub target: InstalledEngramIdentity,
    pub project_root: String,
    pub installation_plan_sha256: String,
    /// The revision of the binding this plan replaces; 0 when the
    /// installation was never upgraded.
    pub from_revision: u64,
    pub from_executable_sha256: String,
    pub to_executable_sha256: String,
    pub from_profile_sha256: String,
    pub to_profile_sha256: String,
    pub plan_sha256: String,
}

impl UpgradePlan {
    fn calculated_sha256(&self) -> Result<String> {
        json_sha256(&(
            "rrflow-upgrade-plan-v1",
            self.format_version,
            &self.target,
            &self.project_root,
            &self.installation_plan_sha256,
            self.from_revision,
            &self.from_executable_sha256,
            &self.to_executable_sha256,
            &self.from_profile_sha256,
            &self.to_profile_sha256,
        ))
    }

    fn validate(&self) -> Result<()> {
        if self.format_version != PLAN_FORMAT || self.plan_sha256 != self.calculated_sha256()? {
            return Err(ServiceError::Contract(
                "upgrade plan is inconsistent or corrupt".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradeReceipt {
    pub plan_sha256: String,
    pub target: InstalledEngramIdentity,
    pub binding: ExecutableBinding,
    /// True when an earlier attempt had already bound the store and this one
    /// only completed it.
    pub resumed: bool,
}

/// Replaces the binding's copy beside the locator. The store holds the
/// binding itself: a copy lost between the two steps here is written again by
/// applying the same plan.
fn write_copy(path: &AnchoredPath, bytes: &[u8]) -> Result<()> {
    let storage = |error: std::io::Error| ServiceError::Storage(error.to_string());
    if path.try_exists().map_err(storage)? {
        path.remove_file().map_err(storage)?;
    }
    write_private_anchored(path, bytes).map_err(storage)
}

fn refused<T>(reason: &str) -> Result<T> {
    Err(ServiceError::Contract(reason.into()))
}

impl RrdEngine {
    /// The profile digest this installation accepts now, for a check made
    /// while the engine is open.
    pub(in crate::engine) fn bound_profile_sha256(
        &self,
        installed: &InstalledEngramRecord,
    ) -> Result<String> {
        match self.storage.control().get(BINDING_KEY)? {
            Some(bytes) => {
                let binding: ExecutableBinding = decode_json(&bytes, "executable binding")?;
                binding.validate()?;
                if binding.plan_sha256 != installed.installation.plan_sha256 {
                    return Err(ServiceError::ProjectBindingMismatch);
                }
                Ok(binding.profile_sha256)
            }
            None => Ok(installed.installation.profile_sha256.clone()),
        }
    }

    /// What binding this installation to `executable` would change. Every
    /// other check an opening makes is made; nothing is changed.
    pub fn plan_upgrade(project: &Path, executable: &Path) -> Result<UpgradePlan> {
        let filesystem = canonical_project_root(project, false)?;
        Self::with_installed_binding(
            &filesystem,
            executable,
            &HostSystemClock,
            "install.upgrade.plan",
            BindingCheck::Upgrade,
            |inspection| {
                if inspection
                    .accepted
                    .require(&inspection.executable_sha256, &inspection.profile_sha256)
                    .is_ok()
                {
                    return refused("this installation already accepts this executable");
                }
                let mut plan = UpgradePlan {
                    format_version: PLAN_FORMAT,
                    target: inspection.locator.identity.clone(),
                    project_root: std::fs::canonicalize(project)
                        .map_err(|error| ServiceError::Storage(error.to_string()))?
                        .display()
                        .to_string(),
                    installation_plan_sha256: inspection.locator.plan_sha256.clone(),
                    from_revision: inspection.accepted.revision,
                    from_executable_sha256: inspection.accepted.executable_sha256.clone(),
                    to_executable_sha256: inspection.executable_sha256.clone(),
                    from_profile_sha256: inspection.accepted.profile_sha256.clone(),
                    to_profile_sha256: inspection.profile_sha256.clone(),
                    plan_sha256: String::new(),
                };
                plan.plan_sha256 = plan.calculated_sha256()?;
                Ok(plan)
            },
        )
    }

    /// Binds the installation to `executable` as the plan says. Refused while
    /// a process has the project open, when the plan is not the one read, and
    /// when the project changed since.
    pub fn apply_upgrade(
        project: &Path,
        executable: &Path,
        plan: &UpgradePlan,
        expected_sha256: &str,
        now: u64,
    ) -> Result<UpgradeReceipt> {
        plan.validate()?;
        if plan.plan_sha256 != expected_sha256 {
            return refused("an upgrade needs the digest of the plan that was read");
        }
        let filesystem = canonical_project_root(project, false)?;
        let (filesystem, locator, _) = read_locator_anchored(&filesystem)?;
        let storage_root = safe_join(&filesystem, &locator.storage_root)?;
        if is_database_held(&storage_root)
            .map_err(|error| ServiceError::Storage(error.to_string()))?
        {
            return Err(ServiceError::StorageConflict(
                "this project is running; stop it before it is upgraded".into(),
            ));
        }
        // A worker's store holds the installation whole, the binding too, so
        // it is bound with the project. One that is running cannot be.
        let workers = worker_store::roots(&filesystem, &locator.identity.instance_id)?;
        for (name, root) in &workers {
            if is_database_held(root).map_err(|error| ServiceError::Storage(error.to_string()))? {
                return Err(ServiceError::StorageConflict(format!(
                    "worker {name} is running; stop it before the project is upgraded"
                )));
            }
        }
        let options = super::super::instance::installed_storage_options(&locator.storage)?;
        let bind_workers = |bytes: &[u8], at: u64, id: &str| -> Result<()> {
            for (_, root) in &workers {
                let store = rrflow_kv::RrflowKvStore::open_existing_anchored(root, options)?;
                let held = rrflow_kv::Repositories::control(&store).get(BINDING_KEY)?;
                if held.as_deref() != Some(bytes) {
                    rrflow_kv::Repositories::control(&store).commit_batch(&[
                        ControlTransition {
                            key: BINDING_KEY.into(),
                            expected: held,
                            replacement: Some(bytes.to_vec()),
                            at,
                            actor: "rrflow-upgrade".into(),
                            action: "install.executable_bound".into(),
                            request_id: format!("upgrade-{id}"),
                            operation_id: format!("upgrade-{id}"),
                        },
                    ])?;
                }
            }
            Ok(())
        };
        let binding_file = filesystem.managed(BINDING_FILE)?;
        let store = rrflow_kv::RrflowKvStore::open_existing_anchored(
            &storage_root,
            super::super::instance::installed_storage_options(&locator.storage)?,
        )?;
        let current = rrflow_kv::Repositories::control(&store).get(BINDING_KEY)?;

        // An attempt that bound the store and stopped before the copy beside
        // the locator is finished here, by the same plan.
        if let Some(bytes) = &current {
            let bound: ExecutableBinding = decode_json(bytes, "executable binding")?;
            bound.validate()?;
            if bound.plan_sha256 == plan.installation_plan_sha256
                && bound.revision == plan.from_revision + 1
                && bound.executable_sha256 == plan.to_executable_sha256
                && bound.profile_sha256 == plan.to_profile_sha256
            {
                drop(store);
                bind_workers(bytes, now, &plan.plan_sha256[..32])?;
                write_copy(&binding_file, bytes)?;
                return Ok(UpgradeReceipt {
                    plan_sha256: plan.plan_sha256.clone(),
                    target: plan.target.clone(),
                    binding: bound,
                    resumed: true,
                });
            }
        }
        drop(store);
        if Self::plan_upgrade(project, executable)? != *plan {
            return refused("this project has changed since the plan was made; make a new plan");
        }

        let mut binding = ExecutableBinding {
            format_version: BINDING_FORMAT,
            plan_sha256: plan.installation_plan_sha256.clone(),
            revision: plan.from_revision + 1,
            executable_sha256: plan.to_executable_sha256.clone(),
            profile_sha256: plan.to_profile_sha256.clone(),
            previous_executable_sha256: plan.from_executable_sha256.clone(),
            previous_profile_sha256: plan.from_profile_sha256.clone(),
            bound_at_unix_ms: now,
            binding_sha256: String::new(),
        };
        binding.binding_sha256 = binding.calculated_sha256()?;
        let bytes = serde_json::to_vec(&binding)
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let store = rrflow_kv::RrflowKvStore::open_existing_anchored(
            &storage_root,
            super::super::instance::installed_storage_options(&locator.storage)?,
        )?;
        rrflow_kv::Repositories::control(&store).commit_batch(&[ControlTransition {
            key: BINDING_KEY.into(),
            expected: current,
            replacement: Some(bytes.clone()),
            at: now,
            actor: "rrflow-upgrade".into(),
            action: "install.executable_bound".into(),
            request_id: format!("upgrade-{}", &plan.plan_sha256[..32]),
            operation_id: format!("upgrade-{}", &plan.plan_sha256[..32]),
        }])?;
        drop(store);
        bind_workers(&bytes, now, &plan.plan_sha256[..32])?;
        write_copy(&binding_file, &bytes)?;
        Ok(UpgradeReceipt {
            plan_sha256: plan.plan_sha256.clone(),
            target: plan.target.clone(),
            binding,
            resumed: false,
        })
    }
}
