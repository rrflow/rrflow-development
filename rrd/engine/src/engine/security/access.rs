//! The instance's access as a caller may read it: what the security authority
//! holds, without any credential or key digest.

use super::super::*;
use rrd_contract::{
    AccessBinding, AccessChange, AccessChangeResult, AccessDataPolicy, AccessGrant, AccessIssuer,
    AccessPredicate, AccessPrincipal, AccessPrincipalKind, AccessRole, AccessSnapshot,
    ChangeAccess, IssuedCredential, SessionPermissions,
};

/// Bytes of entropy in a key the engine issues for a principal.
const ISSUED_CREDENTIAL_BYTES: usize = 32;

impl RrdEngine {
    /// Who may sign in and what they may do, at the current policy revision.
    /// An instance whose security was never initialized answers `enforced:
    /// false` and empty lists.
    pub fn read_access(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<AccessSnapshot> {
        self.authorize(
            session_id,
            token,
            SecurityAction::SecurityRead,
            now,
            request_id,
            operation_id,
        )?;
        let repository =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone());
        snapshot(repository.load()?, &repository.load_passwords()?)
    }

    /// What the calling session's principal may do: its own grants and its
    /// roles'. Any principal that may hold a session may ask.
    pub fn read_session_permissions(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionPermissions> {
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SessionCreate,
            now,
            request_id,
            operation_id,
        )?;
        let state = rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone())
            .load()?;
        let permissions = match (state, session.principal_id) {
            (Some(state), Some(principal_id)) => SessionPermissions {
                enforced: true,
                revision: state.revision,
                grants: grants(state.effective_grants(&principal_id)?)?,
                principal_id: Some(principal_id),
            },
            _ => SessionPermissions {
                enforced: false,
                revision: 0,
                principal_id: None,
                grants: Vec::new(),
            },
        };
        permissions
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(permissions)
    }

    /// What a set of changes would leave, storing nothing. The caller must
    /// be allowed to administer access and must still be allowed to after.
    pub fn preview_access_change(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ChangeAccess,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<AccessChangeResult> {
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SecurityAdmin,
            now,
            request_id,
            operation_id,
        )?;
        let next = self.next_access(session.principal_id, request, now)?;
        Ok(AccessChangeResult {
            applied: false,
            access: snapshot(Some(next.state), &next.passwords)?,
            issued: Vec::new(),
        })
    }

    /// Stores the access a set of changes leaves as the next revision: all of
    /// the changes or none.
    pub fn apply_access_change(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ChangeAccess,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<AccessChangeResult> {
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::SecurityAdmin,
            now,
            request_id,
            operation_id,
        )?;
        let next = self.next_access(session.principal_id, request, now)?;
        let repository =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone());
        if next.passwords_changed {
            // The authority and the password verifiers are stored together.
            repository.replace_with_passwords(
                request.expected_revision,
                (next.state.clone(), &next.passwords),
                now,
                "rrd-engine-access-change",
                request_id,
                operation_id,
            )?;
        } else {
            repository.replace(
                request.expected_revision,
                next.state.clone(),
                now,
                "rrd-engine-access-change",
                request_id,
                operation_id,
            )?;
        }
        Ok(AccessChangeResult {
            applied: true,
            access: snapshot(Some(next.state), &next.passwords)?,
            issued: next.issued,
        })
    }

    /// The authority after `request`, checked against the current revision
    /// and against locking its author out, with the keys generated for it
    /// and the password verifiers as the request leaves them. A caller that
    /// does not store the authority drops the keys.
    fn next_access(
        &self,
        author: Option<CanonicalId>,
        request: &ChangeAccess,
        now: u64,
    ) -> Result<NextAccess> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let repository =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone());
        let current = repository.load()?;
        let (Some(current), Some(author)) = (current, author) else {
            return Err(ServiceError::Contract(
                "this engine does not enforce access, so there is nothing to change".into(),
            ));
        };
        if current.revision != request.expected_revision {
            return Err(ServiceError::ConfigurationConflict(format!(
                "access is at revision {}, not {}; read it again before changing it",
                current.revision, request.expected_revision
            )));
        }
        let mut keys = Vec::new();
        let changes = request
            .changes
            .iter()
            .map(|change| authority_change(change, now, &mut keys))
            .collect::<Result<Vec<_>>>()?;
        let next = current.changed(&changes, &author, &self.instance_resource(), now)?;
        let issued = keys
            .into_iter()
            .filter_map(|(principal_id, credential)| {
                let credential_revision = next.principals.get(&principal_id)?.credential_revision;
                Some(IssuedCredential {
                    principal_id,
                    credential_revision,
                    credential,
                })
            })
            .collect();
        let stored = repository.load_passwords()?;
        let mut passwords = stored.clone();
        for change in &request.changes {
            match change {
                AccessChange::SetPassword {
                    principal_id,
                    verifier,
                } => {
                    passwords
                        .verifiers
                        .insert(principal_id.clone(), verifier.clone());
                }
                AccessChange::ClearPassword { principal_id } => {
                    passwords.verifiers.remove(principal_id).ok_or_else(|| {
                        ServiceError::Contract(format!(
                            "principal {} has no password to take away",
                            principal_id.as_str()
                        ))
                    })?;
                }
                _ => {}
            }
        }
        // A removed principal's password goes with it.
        passwords.retain_known(&next);
        Ok(NextAccess {
            passwords_changed: passwords != stored,
            state: next,
            issued,
            passwords,
        })
    }
}

/// What a set of changes leaves: the authority, the keys issued for it and
/// the password verifiers.
struct NextAccess {
    state: rrflow_security::SecurityState,
    issued: Vec<IssuedCredential>,
    passwords: rrflow_security::PasswordBook,
    passwords_changed: bool,
}

fn snapshot(
    state: Option<rrflow_security::SecurityState>,
    passwords: &rrflow_security::PasswordBook,
) -> Result<AccessSnapshot> {
    let snapshot = match state {
        None => AccessSnapshot {
            enforced: false,
            revision: 0,
            principals: Vec::new(),
            roles: Vec::new(),
            bindings: Vec::new(),
            issuers: Vec::new(),
        },
        Some(state) => AccessSnapshot {
            enforced: true,
            revision: state.revision,
            principals: state
                .principals
                .into_values()
                .map(|entry| {
                    let has_password = passwords.holds(&entry.id);
                    Ok(AccessPrincipal {
                        has_password,
                        ..principal(entry)?
                    })
                })
                .collect::<Result<_>>()?,
            roles: state
                .roles
                .into_values()
                .map(|role| {
                    Ok(AccessRole {
                        id: role.id,
                        inherits: role.inherits,
                        grants: grants(role.grants)?,
                    })
                })
                .collect::<Result<_>>()?,
            bindings: state
                .identity_bindings
                .into_values()
                .map(|binding| AccessBinding {
                    id: binding.id,
                    issuer: binding.issuer,
                    subject: binding.subject,
                    audience: binding.audience,
                    principal_id: binding.principal_id,
                    disabled: binding.disabled,
                })
                .collect(),
            issuers: state
                .jwt_issuers
                .into_values()
                .map(|issuer| AccessIssuer {
                    id: issuer.id,
                    issuer: issuer.issuer,
                    audience: issuer.audience,
                    key_id: issuer.key_id,
                    not_before_unix_ms: issuer.not_before_unix_ms,
                    expires_at_unix_ms: issuer.expires_at_unix_ms,
                    disabled: issuer.disabled,
                })
                .collect(),
        },
    };
    snapshot
        .validate()
        .map_err(|error| ServiceError::Contract(error.to_string()))?;
    Ok(snapshot)
}

/// A new key as lowercase hexadecimal, and the digest the authority stores.
fn issue_credential() -> Result<(String, String)> {
    let mut entropy = [0_u8; ISSUED_CREDENTIAL_BYTES];
    getrandom::fill(&mut entropy)
        .map_err(|error| ServiceError::Storage(format!("credential entropy failed: {error}")))?;
    let mut credential = String::with_capacity(ISSUED_CREDENTIAL_BYTES * 2);
    for byte in entropy {
        use std::fmt::Write as _;
        write!(&mut credential, "{byte:02x}").expect("writing to String cannot fail");
    }
    let digest = digest::sha256_hex(credential.as_bytes());
    Ok((credential, digest))
}

fn authority_change(
    change: &AccessChange,
    now: u64,
    keys: &mut Vec<(CanonicalId, String)>,
) -> Result<rrflow_security::AuthorityChange> {
    use rrflow_security::AuthorityChange;
    Ok(match change {
        AccessChange::PutRole { role } => AuthorityChange::PutRole(rrflow_security::Role {
            id: role.id.clone(),
            inherits: role.inherits.clone(),
            grants: role
                .grants
                .iter()
                .map(resource_grant)
                .collect::<Result<_>>()?,
        }),
        AccessChange::RemoveRole { role_id } => AuthorityChange::RemoveRole(role_id.clone()),
        AccessChange::SetPrincipalRoles {
            principal_id,
            role_ids,
        } => AuthorityChange::SetPrincipalRoles {
            principal_id: principal_id.clone(),
            role_ids: role_ids.clone(),
        },
        AccessChange::SetPrincipalDisabled {
            principal_id,
            disabled,
        } => AuthorityChange::SetPrincipalDisabled {
            principal_id: principal_id.clone(),
            disabled: *disabled,
        },
        AccessChange::AddPrincipal { principal } => {
            let (credential, credential_sha256) = issue_credential()?;
            keys.push((principal.id.clone(), credential));
            AuthorityChange::AddPrincipal(rrflow_security::Principal {
                id: principal.id.clone(),
                kind: match principal.kind {
                    AccessPrincipalKind::User => rrflow_security::PrincipalKind::User,
                    AccessPrincipalKind::Service => rrflow_security::PrincipalKind::Service,
                    AccessPrincipalKind::Node => rrflow_security::PrincipalKind::Node,
                },
                credential_sha256,
                credential_revision: 1,
                not_before_unix_ms: now.max(1),
                expires_at_unix_ms: principal.expires_at_unix_ms.unwrap_or(u64::MAX),
                disabled: false,
                role_ids: principal.role_ids.clone(),
                grants: principal
                    .grants
                    .iter()
                    .map(resource_grant)
                    .collect::<Result<_>>()?,
            })
        }
        AccessChange::RemovePrincipal { principal_id } => {
            AuthorityChange::RemovePrincipal(principal_id.clone())
        }
        AccessChange::RotateCredential { principal_id } => {
            let (credential, credential_sha256) = issue_credential()?;
            keys.push((principal_id.clone(), credential));
            AuthorityChange::SetCredential {
                principal_id: principal_id.clone(),
                credential_sha256,
            }
        }
        // The verifier itself is stored beside the authority (`next_access`);
        // in the authority the change ends the principal's open sessions.
        AccessChange::SetPassword { principal_id, .. }
        | AccessChange::ClearPassword { principal_id } => {
            AuthorityChange::EndSessions(principal_id.clone())
        }
    })
}

fn resource_grant(grant: &AccessGrant) -> Result<rrflow_security::ResourceGrant> {
    let predicate = |predicate: &AccessPredicate| {
        Ok(rrflow_security::PolicyPredicate {
            field: predicate.field.clone(),
            value: runtime_value(&predicate.value)?,
        })
    };
    Ok(rrflow_security::ResourceGrant {
        action: grant.action,
        resource_prefix: grant.resource_prefix.clone(),
        data_policy: grant
            .data_policy
            .as_ref()
            .map(|policy| {
                Ok::<_, ServiceError>(rrflow_security::DataPolicy {
                    tenant: policy.tenant.as_ref().map(predicate).transpose()?,
                    rows: policy.rows.iter().map(predicate).collect::<Result<_>>()?,
                    allowed_fields: policy.allowed_fields.clone(),
                })
            })
            .transpose()?,
    })
}

fn principal(principal: rrflow_security::Principal) -> Result<AccessPrincipal> {
    Ok(AccessPrincipal {
        id: principal.id,
        kind: match principal.kind {
            rrflow_security::PrincipalKind::User => AccessPrincipalKind::User,
            rrflow_security::PrincipalKind::Service => AccessPrincipalKind::Service,
            rrflow_security::PrincipalKind::Node => AccessPrincipalKind::Node,
        },
        credential_revision: principal.credential_revision,
        not_before_unix_ms: principal.not_before_unix_ms,
        expires_at_unix_ms: principal.expires_at_unix_ms,
        disabled: principal.disabled,
        role_ids: principal.role_ids,
        grants: grants(principal.grants)?,
        has_password: false,
    })
}

fn grants(grants: Vec<rrflow_security::ResourceGrant>) -> Result<Vec<AccessGrant>> {
    grants
        .into_iter()
        .map(|grant| {
            Ok(AccessGrant {
                action: grant.action,
                resource_prefix: grant.resource_prefix,
                data_policy: grant.data_policy.map(data_policy).transpose()?,
            })
        })
        .collect()
}

fn data_policy(policy: rrflow_security::DataPolicy) -> Result<AccessDataPolicy> {
    let predicate = |predicate: rrflow_security::PolicyPredicate| {
        Ok(AccessPredicate {
            value: query_value(&predicate.value)?,
            field: predicate.field,
        })
    };
    Ok(AccessDataPolicy {
        tenant: policy.tenant.map(predicate).transpose()?,
        rows: policy
            .rows
            .into_iter()
            .map(predicate)
            .collect::<Result<_>>()?,
        allowed_fields: policy.allowed_fields,
    })
}
