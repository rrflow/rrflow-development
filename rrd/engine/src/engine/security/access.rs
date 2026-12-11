//! The instance's access as a caller may read it: what the security authority
//! holds, without any credential or key digest.

use super::super::*;
use rrd_contract::{
    AccessBinding, AccessChange, AccessChangeResult, AccessDataPolicy, AccessGrant, AccessIssuer,
    AccessPredicate, AccessPrincipal, AccessPrincipalKind, AccessRole, AccessSnapshot,
    ChangeAccess,
};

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
        let state = rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone())
            .load()?;
        snapshot(state)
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
        Ok(AccessChangeResult {
            applied: false,
            access: snapshot(Some(self.next_access(
                session.principal_id,
                request,
                now,
            )?))?,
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
        rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone()).replace(
            request.expected_revision,
            next.clone(),
            now,
            "rrd-engine-access-change",
            request_id,
            operation_id,
        )?;
        Ok(AccessChangeResult {
            applied: true,
            access: snapshot(Some(next))?,
        })
    }

    /// The authority after `request`, checked against the current revision
    /// and against locking its author out.
    fn next_access(
        &self,
        author: Option<CanonicalId>,
        request: &ChangeAccess,
        now: u64,
    ) -> Result<rrflow_security::SecurityState> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let current =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone())
                .load()?;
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
        let changes = request
            .changes
            .iter()
            .map(authority_change)
            .collect::<Result<Vec<_>>>()?;
        Ok(current.changed(&changes, &author, &self.instance_resource(), now)?)
    }
}

fn snapshot(state: Option<rrflow_security::SecurityState>) -> Result<AccessSnapshot> {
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
                .map(principal)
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

fn authority_change(change: &AccessChange) -> Result<rrflow_security::AuthorityChange> {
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
