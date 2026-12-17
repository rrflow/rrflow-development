use super::super::*;
use rrd_contract::{
    ExecuteFunction, ListFunctionCatalogue, ListFunctionRuntimes, ReadFunctionLineage,
    ReplaceFunctionCatalogue,
};

impl AppState {
    pub(in crate::http) fn read_function_catalogue(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ListFunctionCatalogue, _, _>(
            headers,
            body,
            now,
            RrdOperation::FunctionCatalogueRead,
            None,
            |envelope, session, token| {
                self.service
                    .function_catalogue(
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

    pub(in crate::http) fn read_function_lineage(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ReadFunctionLineage, _, _>(
            headers,
            body,
            now,
            RrdOperation::FunctionCatalogueRead,
            None,
            |envelope, session, token| {
                self.service
                    .function_lineage(
                        session,
                        token,
                        &envelope.payload,
                        now,
                        envelope.context.request_id.as_str(),
                        envelope.context.operation_id.as_str(),
                    )
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn read_function_runtimes(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ListFunctionRuntimes, _, _>(
            headers,
            body,
            now,
            RrdOperation::FunctionCatalogueRead,
            None,
            |envelope, session, token| {
                self.service
                    .function_runtimes(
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

    pub(in crate::http) fn replace_function_catalogue(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ReplaceFunctionCatalogue, _, _>(
            headers,
            body,
            now,
            RrdOperation::FunctionCatalogueWrite,
            None,
            |envelope, session, token| {
                self.service
                    .replace_function_catalogue(
                        session,
                        token,
                        &envelope.payload,
                        now,
                        envelope.context.request_id.as_str(),
                        envelope.context.operation_id.as_str(),
                    )
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn execute_function(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ExecuteFunction, _, _>(
            headers,
            body,
            now,
            RrdOperation::FunctionExecute,
            None,
            |envelope, session, token| {
                self.service
                    .execute_function(
                        session,
                        token,
                        &envelope.payload,
                        now,
                        envelope.context.request_id.as_str(),
                        envelope.context.operation_id.as_str(),
                    )
                    .map_err(api_error)
            },
        )
    }
}
