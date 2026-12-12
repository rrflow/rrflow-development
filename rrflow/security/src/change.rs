//! Changes to the authority: a role put or removed, what a principal holds,
//! and a principal added, removed or given a new credential. Each set of
//! changes yields the next revision or nothing.

use super::*;

/// One change to who may do what. A credential arrives here only as the
/// digest of a key the engine has just generated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorityChange {
    /// Adds the role, or replaces the one with its identifier.
    PutRole(Role),
    /// Removes a role no principal holds and no role inherits.
    RemoveRole(CanonicalId),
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
    /// Adds a principal that does not exist yet.
    AddPrincipal(Principal),
    /// Removes a principal no outside identity is bound to.
    RemovePrincipal(CanonicalId),
    /// Replaces a principal's credential, so its old key and every session
    /// opened with it stop working.
    SetCredential {
        principal_id: CanonicalId,
        credential_sha256: String,
    },
    /// Ends every session a principal has open, because what it signs in
    /// with has changed: its password was set or taken away.
    EndSessions(CanonicalId),
}

impl SecurityState {
    /// The authority after `changes`, one revision later.
    ///
    /// Refused, leaving nothing changed: a principal or role that does not
    /// exist, removing a role still held or inherited, any result the
    /// authority's own validation rejects, and any result in which `author`
    /// could no longer administer `resource` at `at`. The last rule means an
    /// authority always keeps someone who can change it.
    pub fn changed(
        &self,
        changes: &[AuthorityChange],
        author: &CanonicalId,
        resource: &ResourcePath,
        at: u64,
    ) -> Result<Self> {
        let mut next = self.clone();
        for change in changes {
            match change {
                AuthorityChange::PutRole(role) => {
                    next.roles.insert(role.id.clone(), role.clone());
                }
                AuthorityChange::RemoveRole(role_id) => {
                    if next.roles.remove(role_id).is_none() {
                        return Err(invalid_change(format!(
                            "role {} does not exist",
                            role_id.as_str()
                        )));
                    }
                    let held = next
                        .principals
                        .values()
                        .any(|principal| principal.role_ids.contains(role_id));
                    let inherited = next
                        .roles
                        .values()
                        .any(|role| role.inherits.contains(role_id));
                    if held || inherited {
                        return Err(invalid_change(format!(
                            "role {} is still held by a principal or inherited by a role",
                            role_id.as_str()
                        )));
                    }
                }
                AuthorityChange::SetPrincipalRoles {
                    principal_id,
                    role_ids,
                } => {
                    if let Some(missing) =
                        role_ids.iter().find(|role| !next.roles.contains_key(*role))
                    {
                        return Err(invalid_change(format!(
                            "role {} does not exist",
                            missing.as_str()
                        )));
                    }
                    principal_mut(&mut next, principal_id)?.role_ids = role_ids.clone();
                }
                AuthorityChange::SetPrincipalDisabled {
                    principal_id,
                    disabled,
                } => {
                    principal_mut(&mut next, principal_id)?.disabled = *disabled;
                }
                AuthorityChange::AddPrincipal(principal) => {
                    if next.principals.contains_key(&principal.id) {
                        return Err(invalid_change(format!(
                            "principal {} already exists",
                            principal.id.as_str()
                        )));
                    }
                    next.principals
                        .insert(principal.id.clone(), principal.clone());
                }
                AuthorityChange::RemovePrincipal(principal_id) => {
                    if next.principals.remove(principal_id).is_none() {
                        return Err(invalid_change(format!(
                            "principal {} does not exist",
                            principal_id.as_str()
                        )));
                    }
                    if next
                        .identity_bindings
                        .values()
                        .any(|binding| &binding.principal_id == principal_id)
                    {
                        return Err(invalid_change(format!(
                            "principal {} still has an outside identity bound to it",
                            principal_id.as_str()
                        )));
                    }
                }
                AuthorityChange::SetCredential {
                    principal_id,
                    credential_sha256,
                } => {
                    let principal = principal_mut(&mut next, principal_id)?;
                    principal.credential_sha256 = credential_sha256.clone();
                    advance_credential_revision(principal)?;
                }
                AuthorityChange::EndSessions(principal_id) => {
                    advance_credential_revision(principal_mut(&mut next, principal_id)?)?;
                }
            }
        }
        next.revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| invalid_change("the policy revision cannot advance".into()))?;
        next.validate()?;
        compile_authorization(&next, author, Action::SecurityAdmin, resource, at).map_err(
            |_| {
                invalid_change(
                    "the change would leave its author unable to administer access".into(),
                )
            },
        )?;
        Ok(next)
    }
}

fn principal_mut<'a>(state: &'a mut SecurityState, id: &CanonicalId) -> Result<&'a mut Principal> {
    state
        .principals
        .get_mut(id)
        .ok_or_else(|| invalid_change(format!("principal {} does not exist", id.as_str())))
}

/// A session is bound to the credential revision it was opened at, so
/// advancing the revision ends the principal's open sessions.
fn advance_credential_revision(principal: &mut Principal) -> Result<()> {
    principal.credential_revision = principal
        .credential_revision
        .checked_add(1)
        .ok_or_else(|| invalid_change("the credential revision cannot advance".into()))?;
    Ok(())
}

fn invalid_change(message: String) -> Error {
    Error::Invalid(message)
}
