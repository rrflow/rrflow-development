use super::super::*;
use rrd_contract::{CloseMemory, ListMemories, ReadMemory, SaveMemory};

impl AppState {
    pub(in crate::http) fn save_memory(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<SaveMemory, _, _>(
            headers,
            body,
            now,
            RrdOperation::MemoryWrite,
            None,
            |envelope, session, token| {
                self.service
                    .save_memory(session, token, &envelope.payload, &envelope.context, now)
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn close_memory(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<CloseMemory, _, _>(
            headers,
            body,
            now,
            RrdOperation::MemoryWrite,
            None,
            |envelope, session, token| {
                self.service
                    .close_memory(session, token, &envelope.payload, &envelope.context, now)
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn list_memories(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ListMemories, _, _>(
            headers,
            body,
            now,
            RrdOperation::MemoryContextRead,
            None,
            |envelope, session, token| {
                self.service
                    .list_memories(session, token, &envelope.payload, &envelope.context, now)
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn read_memory(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ReadMemory, _, _>(
            headers,
            body,
            now,
            RrdOperation::MemoryContextRead,
            None,
            |envelope, session, token| {
                self.service
                    .read_memory(session, token, &envelope.payload, &envelope.context, now)
                    .map_err(api_error)
            },
        )
    }
}
