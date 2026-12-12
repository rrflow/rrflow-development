use super::super::*;
use rrd_contract::{ChangeAccess, ReadAccess, ReadSessionPermissions};

impl AppState {
    pub(in crate::http) fn read_access(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ReadAccess, _, _>(
            headers,
            body,
            now,
            RrdOperation::SecurityRead,
            None,
            |envelope, session, token| {
                self.service
                    .read_access(
                        session,
                        token,
                        now,
                        envelope.context.request_id.as_str(),
                        envelope.context.operation_id.as_str(),
                    )
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn change_access(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
        apply: bool,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ChangeAccess, _, _>(
            headers,
            body,
            now,
            if apply {
                RrdOperation::SecurityAdmin
            } else {
                RrdOperation::SecurityPreview
            },
            None,
            |envelope, session, token| {
                let (request_id, operation_id) = (
                    envelope.context.request_id.as_str(),
                    envelope.context.operation_id.as_str(),
                );
                if apply {
                    self.service.apply_access_change(
                        session,
                        token,
                        &envelope.payload,
                        now,
                        request_id,
                        operation_id,
                    )
                } else {
                    self.service.preview_access_change(
                        session,
                        token,
                        &envelope.payload,
                        now,
                        request_id,
                        operation_id,
                    )
                }
                .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn read_session_permissions(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ReadSessionPermissions, _, _>(
            headers,
            body,
            now,
            RrdOperation::SessionPermissionsRead,
            None,
            |envelope, session, token| {
                self.service
                    .read_session_permissions(
                        session,
                        token,
                        now,
                        envelope.context.request_id.as_str(),
                        envelope.context.operation_id.as_str(),
                    )
                    .map_err(api_error)
            },
        )
    }
}
