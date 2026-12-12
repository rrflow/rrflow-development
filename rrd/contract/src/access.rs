//! Who may sign in and what they may do, as a caller may read it: principals,
//! roles, sign-in bindings and token issuers. No credential or key digest is
//! part of any type here.

use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod password;

pub use password::*;

pub const MAX_ACCESS_PRINCIPALS: usize = 4_096;
pub const MAX_ACCESS_ROLES: usize = 1_024;
pub const MAX_ACCESS_GRANTS: usize = 256;
pub const MAX_ACCESS_BINDINGS: usize = 4_096;
pub const MAX_ACCESS_ISSUERS: usize = 32;

/// The request for the instance's access snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadAccess {}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AccessPrincipalKind {
    User,
    Service,
    Node,
}

/// One field a row must hold with exactly this value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessPredicate {
    pub field: String,
    pub value: QueryValue,
}

/// What a grant narrows a read to: a tenant, rows and fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessDataPolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant: Option<AccessPredicate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<AccessPredicate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_fields: Option<BTreeSet<String>>,
}

/// One action allowed on every resource under a prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessGrant {
    pub action: SecurityAction,
    pub resource_prefix: ResourcePath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_policy: Option<AccessDataPolicy>,
}

impl AccessGrant {
    fn validate(&self) -> Result<()> {
        self.resource_prefix.validate()
    }
}

/// A user, a service or a node that can hold a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessPrincipal {
    pub id: CanonicalId,
    pub kind: AccessPrincipalKind,
    /// Counts credential rotations; the credential itself is never returned.
    pub credential_revision: u64,
    pub not_before_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub disabled: bool,
    pub role_ids: BTreeSet<CanonicalId>,
    pub grants: Vec<AccessGrant>,
    /// Whether it may sign in with a password as well as its key. The
    /// password and its verifier are never returned.
    #[serde(default)]
    pub has_password: bool,
}

/// A named set of grants, with the roles it inherits from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessRole {
    pub id: CanonicalId,
    pub inherits: BTreeSet<CanonicalId>,
    pub grants: Vec<AccessGrant>,
}

/// Maps an identity in a token (issuer, subject, audience) to a principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessBinding {
    pub id: CanonicalId,
    pub issuer: String,
    pub subject: String,
    pub audience: String,
    pub principal_id: CanonicalId,
    pub disabled: bool,
}

/// A token issuer the instance accepts. Its signing key is never returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessIssuer {
    pub id: CanonicalId,
    pub issuer: String,
    pub audience: String,
    pub key_id: CanonicalId,
    pub not_before_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub disabled: bool,
}

/// The instance's access at one policy revision. `enforced` is false, and
/// every list empty, on an instance whose security was never initialized.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessSnapshot {
    pub enforced: bool,
    pub revision: u64,
    pub principals: Vec<AccessPrincipal>,
    pub roles: Vec<AccessRole>,
    pub bindings: Vec<AccessBinding>,
    pub issuers: Vec<AccessIssuer>,
}

impl AccessSnapshot {
    pub fn validate(&self) -> Result<()> {
        if self.principals.len() > MAX_ACCESS_PRINCIPALS
            || self.roles.len() > MAX_ACCESS_ROLES
            || self.bindings.len() > MAX_ACCESS_BINDINGS
            || self.issuers.len() > MAX_ACCESS_ISSUERS
        {
            return invalid("access snapshot is oversized");
        }
        let empty = self.principals.is_empty()
            && self.roles.is_empty()
            && self.bindings.is_empty()
            && self.issuers.is_empty();
        if self.enforced != (self.revision > 0) || (!self.enforced && !empty) {
            return invalid("access snapshot revision and contents disagree with enforcement");
        }
        if self.enforced && self.principals.is_empty() {
            return invalid("an enforced access snapshot holds at least one principal");
        }
        ascending(self.principals.iter().map(|entry| &entry.id), "principals")?;
        ascending(self.roles.iter().map(|entry| &entry.id), "roles")?;
        ascending(self.bindings.iter().map(|entry| &entry.id), "bindings")?;
        ascending(self.issuers.iter().map(|entry| &entry.id), "issuers")?;
        let roles: BTreeSet<&CanonicalId> = self.roles.iter().map(|role| &role.id).collect();
        let principals: BTreeSet<&CanonicalId> =
            self.principals.iter().map(|entry| &entry.id).collect();
        for principal in &self.principals {
            if principal.credential_revision == 0
                || principal.not_before_unix_ms >= principal.expires_at_unix_ms
                || principal.grants.len() > MAX_ACCESS_GRANTS
                || principal.role_ids.iter().any(|role| !roles.contains(role))
            {
                return invalid("access principal is invalid or names an unknown role");
            }
            for grant in &principal.grants {
                grant.validate()?;
            }
        }
        for role in &self.roles {
            if role.grants.len() > MAX_ACCESS_GRANTS
                || role.inherits.iter().any(|parent| !roles.contains(parent))
            {
                return invalid("access role is oversized or inherits an unknown role");
            }
            for grant in &role.grants {
                grant.validate()?;
            }
        }
        if self
            .bindings
            .iter()
            .any(|binding| !principals.contains(&binding.principal_id))
        {
            return invalid("access binding names an unknown principal");
        }
        Ok(())
    }
}

pub const MAX_ACCESS_CHANGES: usize = 64;

/// One change to who may do what. None of them touches a credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum AccessChange {
    /// Adds the role, or replaces the one with its identifier.
    PutRole { role: AccessRole },
    /// Removes a role no principal holds and no role inherits.
    RemoveRole { role_id: CanonicalId },
    /// Replaces the roles one principal holds.
    SetPrincipalRoles {
        principal_id: CanonicalId,
        role_ids: BTreeSet<CanonicalId>,
    },
    /// Stops a principal from signing in, or lets it again.
    SetPrincipalDisabled {
        principal_id: CanonicalId,
        disabled: bool,
    },
    /// Adds a principal. The engine generates its key and returns it once,
    /// in the answer to the apply.
    AddPrincipal { principal: NewAccessPrincipal },
    /// Removes a principal no outside identity is bound to.
    RemovePrincipal { principal_id: CanonicalId },
    /// Gives a principal a new key, returned once. Its old key and every
    /// session opened with it stop working.
    RotateCredential { principal_id: CanonicalId },
    /// Sets the password a principal signs in with, as a verifier the caller
    /// derived (`PasswordVerifier::derive`); the password itself is never
    /// sent in a request body. Its open sessions end.
    SetPassword {
        principal_id: CanonicalId,
        verifier: PasswordVerifier,
    },
    /// Takes a principal's password away. Its open sessions end.
    ClearPassword { principal_id: CanonicalId },
}

/// A principal to add. It may sign in from the moment it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewAccessPrincipal {
    pub id: CanonicalId,
    pub kind: AccessPrincipalKind,
    #[serde(default)]
    pub role_ids: BTreeSet<CanonicalId>,
    #[serde(default)]
    pub grants: Vec<AccessGrant>,
    /// When it stops being valid; absent for no end date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_unix_ms: Option<u64>,
}

/// Changes to apply to the access at `expected_revision`, in order, as one
/// step: all of them or none. The same request previews and applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeAccess {
    pub expected_revision: u64,
    pub changes: Vec<AccessChange>,
}

impl ChangeAccess {
    pub fn validate(&self) -> Result<()> {
        if self.expected_revision == 0
            || self.changes.is_empty()
            || self.changes.len() > MAX_ACCESS_CHANGES
        {
            return invalid("an access change names a revision and 1..=64 changes");
        }
        for change in &self.changes {
            let grants = match change {
                AccessChange::PutRole { role } => &role.grants,
                AccessChange::AddPrincipal { principal } => {
                    if principal.grants.is_empty() && principal.role_ids.is_empty() {
                        return invalid("a new principal holds a grant or a role");
                    }
                    &principal.grants
                }
                AccessChange::SetPassword { verifier, .. } => {
                    verifier.validate()?;
                    continue;
                }
                _ => continue,
            };
            if grants.len() > MAX_ACCESS_GRANTS {
                return invalid("access grants are oversized");
            }
            for grant in grants {
                grant.validate()?;
            }
        }
        Ok(())
    }
}

/// A key the engine generated for a principal. It is returned once, in the
/// answer to the apply that stored its digest, and kept nowhere.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IssuedCredential {
    pub principal_id: CanonicalId,
    pub credential_revision: u64,
    pub credential: String,
}

impl std::fmt::Debug for IssuedCredential {
    /// Never prints the key.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IssuedCredential")
            .field("principal_id", &self.principal_id)
            .field("credential_revision", &self.credential_revision)
            .field("credential", &"<redacted>")
            .finish()
    }
}

/// The access as the changes leave it. `applied` is false for a preview,
/// which stores nothing and issues no key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccessChangeResult {
    pub applied: bool,
    pub access: AccessSnapshot,
    /// One key for each principal added or re-keyed by an apply.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issued: Vec<IssuedCredential>,
}

impl AccessChangeResult {
    pub fn validate(&self) -> Result<()> {
        if !self.access.enforced {
            return invalid("a changed access snapshot is enforced");
        }
        if !self.applied && !self.issued.is_empty() {
            return invalid("a preview issues no key");
        }
        for issued in &self.issued {
            let known = self.access.principals.iter().any(|principal| {
                principal.id == issued.principal_id
                    && principal.credential_revision == issued.credential_revision
            });
            let hex = issued.credential.len() >= 64
                && issued
                    .credential
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'));
            if !known || !hex {
                return invalid("an issued key is malformed or names no stored principal");
            }
        }
        self.access.validate()
    }
}

/// The request for what the calling session may do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadSessionPermissions {}

/// What the calling session's principal may do at one policy revision: its
/// own grants and those of every role it holds. When `enforced` is false the
/// engine checks no grant, and the list is empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SessionPermissions {
    pub enforced: bool,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal_id: Option<CanonicalId>,
    pub grants: Vec<AccessGrant>,
}

impl SessionPermissions {
    pub fn validate(&self) -> Result<()> {
        if self.enforced != (self.revision > 0)
            || self.enforced != self.principal_id.is_some()
            || (!self.enforced && !self.grants.is_empty())
            || self.grants.len() > MAX_ACCESS_GRANTS * (MAX_ACCESS_ROLES + 1)
        {
            return invalid("session permissions disagree with enforcement");
        }
        for grant in &self.grants {
            grant.validate()?;
        }
        Ok(())
    }
}

fn ascending<'a>(ids: impl Iterator<Item = &'a CanonicalId>, what: &str) -> Result<()> {
    let mut previous: Option<&CanonicalId> = None;
    for id in ids {
        if previous.is_some_and(|previous| previous >= id) {
            return Err(ContractError(format!(
                "access {what} are not in ascending, unique order"
            )));
        }
        previous = Some(id);
    }
    Ok(())
}
