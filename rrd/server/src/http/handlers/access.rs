use super::super::*;
use rrd_contract::ReadAccess;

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
}
