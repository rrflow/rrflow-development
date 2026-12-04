//! Authorizing a session's caller for an action on a resource, with or
//! without a data policy.

use super::*;

impl RrdEngine {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn authorize(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        action: SecurityAction,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<(Vec<u8>, SessionState)> {
        let (bytes, state, _) = self.authorize_resource_without_data_policy(
            session_id,
            token,
            action,
            &self.instance_resource(),
            now,
            request_id,
            operation_id,
        )?;
        Ok((bytes, state))
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn authorize_resource(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        action: SecurityAction,
        resource: &ResourcePath,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<(
        Vec<u8>,
        SessionState,
        Option<rrflow_security::Authorization>,
    )> {
        self.authorize_resource_with_policy_support(
            session_id,
            token,
            action,
            resource,
            now,
            request_id,
            operation_id,
            true,
        )
    }

    /// Authorizes an operation that cannot enforce row or field restrictions.
    /// The policy check remains inside the audited authorization result so an
    /// embedded denial cannot be recorded as an allowed authorization.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn authorize_resource_without_data_policy(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        action: SecurityAction,
        resource: &ResourcePath,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<(
        Vec<u8>,
        SessionState,
        Option<rrflow_security::Authorization>,
    )> {
        self.authorize_resource_with_policy_support(
            session_id,
            token,
            action,
            resource,
            now,
            request_id,
            operation_id,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn authorize_resource_with_policy_support(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        action: SecurityAction,
        resource: &ResourcePath,
        now: u64,
        request_id: &str,
        operation_id: &str,
        supports_data_policy: bool,
    ) -> Result<(
        Vec<u8>,
        SessionState,
        Option<rrflow_security::Authorization>,
    )> {
        let mut principal_id = None;
        let result = (|| {
            let (bytes, mut state) = self.load_authenticated(session_id, token)?;
            principal_id.clone_from(&state.principal_id);
            self.require_active_or_expire(
                session_id,
                bytes.clone(),
                &mut state,
                now,
                request_id,
                operation_id,
            )?;
            let authorization =
                self.compile_session_authorization(&state, action, resource, now)?;
            if !supports_data_policy
                && authorization
                    .as_ref()
                    .is_some_and(|authorization| authorization.data_policy.is_some())
            {
                return Err(ServiceError::PermissionDenied);
            }
            Ok((bytes, state, authorization))
        })();
        self.record_direct_authorization(
            principal_id,
            action,
            resource,
            now,
            request_id,
            operation_id,
            result.as_ref().err(),
        )?;
        result
    }
}
