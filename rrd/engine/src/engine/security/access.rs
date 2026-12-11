//! The instance's access as a caller may read it: what the security authority
//! holds, without any credential or key digest.

use super::super::*;
use rrd_contract::{
    AccessBinding, AccessDataPolicy, AccessGrant, AccessIssuer, AccessPredicate, AccessPrincipal,
    AccessPrincipalKind, AccessRole, AccessSnapshot,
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
