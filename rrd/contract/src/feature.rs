//! Developer features: capabilities that are switched on and off in the
//! engine and may be used only by a session that holds the permission.
//!
//! A feature is named in this catalogue, not by a caller. Its switch is one
//! engine-owned record, so every client of one engine sees the same answer
//! and a change is in the log with who made it. Using a feature needs the
//! `DeveloperFeatureUse` action; changing one needs `DeveloperFeatureAdmin`.
//! A role that carries the first is what "staff" means to the engine.

use crate::{invalid, CanonicalId, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Strict engine-owned record table holding one row per changed feature.
pub const DEVELOPER_FEATURE_KIND: &str = "rrflow-developer-feature";
pub const MAX_PROJECT_BRANCHES: usize = 4_096;
pub const MAX_PROJECT_BRANCH_NAME_BYTES: usize = 1_024;

/// How far along a feature is. A feature that is not general starts off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum DeveloperFeaturePhase {
    Experimental,
    Preview,
    General,
}

/// Every developer feature the engine knows. A new one is added here.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum DeveloperFeature {
    ProjectBranches,
}

impl DeveloperFeature {
    pub const ALL: [Self; 1] = [Self::ProjectBranches];

    pub const fn key(self) -> &'static str {
        match self {
            Self::ProjectBranches => "project-branches",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::ProjectBranches => {
                "Read the loaded project's Git branches, current branch and worktrees"
            }
        }
    }

    pub const fn phase(self) -> DeveloperFeaturePhase {
        match self {
            Self::ProjectBranches => DeveloperFeaturePhase::Experimental,
        }
    }

    /// The baseline: what the feature is until someone changes it.
    pub const fn enabled_by_default(self) -> bool {
        matches!(self.phase(), DeveloperFeaturePhase::General)
    }

    pub const fn index(self) -> usize {
        match self {
            Self::ProjectBranches => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDeveloperFeatures {
    pub scope: String,
}

impl ListDeveloperFeatures {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)
    }
}

/// One feature as the engine holds it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeveloperFeatureState {
    pub feature: DeveloperFeature,
    pub summary: String,
    pub phase: DeveloperFeaturePhase,
    pub enabled: bool,
    pub enabled_by_default: bool,
    /// Cursor of the change that set it; zero while it is at its baseline.
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_at_unix_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_by: Option<CanonicalId>,
    /// Times the feature was used since this engine process started.
    pub uses_since_start: u64,
    /// Times a use was refused because the feature was off, since start.
    pub refused_since_start: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeveloperFeaturePage {
    pub scope: String,
    pub features: Vec<DeveloperFeatureState>,
}

impl DeveloperFeaturePage {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        if self.features.len() != DeveloperFeature::ALL.len() {
            return invalid("a developer feature page lists every feature once");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetDeveloperFeature {
    pub scope: String,
    pub feature: DeveloperFeature,
    pub enabled: bool,
    /// The revision the caller last saw; a different one is refused.
    pub expected_revision: u64,
}

impl SetDeveloperFeature {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeveloperFeatureResult {
    pub feature: DeveloperFeatureState,
    /// False when the feature already had the value asked for.
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadProjectBranches {
    pub scope: String,
}

impl ReadProjectBranches {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)
    }
}

/// What the project's checkout points at. A branch with no commit yet has a
/// name and no commit; a detached checkout has a commit and no name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectHead {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectBranch {
    pub name: String,
    pub commit: String,
    pub current: bool,
    /// The remote branch it follows, as `remote/name`, when one is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    /// Whether it points at the same commit as the branch it follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_upstream: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectRemoteBranch {
    pub remote: String,
    pub name: String,
    pub commit: String,
}

/// Another checkout of the same repository, as the repository records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectWorktree {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectBranches {
    pub scope: String,
    /// False when the project folder holds no Git repository.
    pub repository: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<ProjectHead>,
    pub branches: Vec<ProjectBranch>,
    pub remote_branches: Vec<ProjectRemoteBranch>,
    pub worktrees: Vec<ProjectWorktree>,
    /// True when more than the limit of branches exist and the rest were left out.
    pub truncated: bool,
    pub read_at_unix_ms: u64,
}

impl ProjectBranches {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        if self.branches.len() + self.remote_branches.len() > MAX_PROJECT_BRANCHES {
            return invalid("a branch read exceeds its limit");
        }
        if self.branches.iter().filter(|branch| branch.current).count() > 1 {
            return invalid("at most one branch is current");
        }
        if !self.repository
            && (self.head.is_some() || !self.branches.is_empty() || !self.worktrees.is_empty())
        {
            return invalid("a folder with no repository has no branches");
        }
        Ok(())
    }
}

fn validate_scope(scope: &str) -> Result<()> {
    if scope.is_empty() || scope.len() > 256 {
        return invalid("scope must be 1 to 256 bytes");
    }
    Ok(())
}
