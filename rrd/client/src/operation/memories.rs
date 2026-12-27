//! Memory operations: save, close, list and read.

use super::*;
use rrd_contract::{
    CloseMemory, ListMemories, MemoryPage, MemoryReadResult, MemoryResult, ReadMemory, SaveMemory,
};

impl RrdClient {
    pub async fn save_memory(
        &self,
        session: &Session,
        request: SaveMemory,
        options: RequestOptions,
    ) -> Result<MemoryResult> {
        let result: MemoryResult = self
            .session_call(
                Method::POST,
                "/v1/memories",
                session,
                request,
                options,
                true,
            )
            .await?;
        result.validate().map_err(contract)?;
        Ok(result)
    }

    pub async fn close_memory(
        &self,
        session: &Session,
        request: CloseMemory,
        options: RequestOptions,
    ) -> Result<MemoryResult> {
        let result: MemoryResult = self
            .session_call(
                Method::POST,
                "/v1/memories/close",
                session,
                request,
                options,
                true,
            )
            .await?;
        result.validate().map_err(contract)?;
        Ok(result)
    }

    pub async fn list_memories(
        &self,
        session: &Session,
        request: ListMemories,
        options: RequestOptions,
    ) -> Result<MemoryPage> {
        let page: MemoryPage = self
            .session_call(
                Method::POST,
                "/v1/memories/list",
                session,
                request,
                options,
                false,
            )
            .await?;
        page.validate().map_err(contract)?;
        Ok(page)
    }

    pub async fn read_memory(
        &self,
        session: &Session,
        request: ReadMemory,
        options: RequestOptions,
    ) -> Result<MemoryReadResult> {
        let result: MemoryReadResult = self
            .session_call(
                Method::POST,
                "/v1/memories/read",
                session,
                request,
                options,
                false,
            )
            .await?;
        result.validate().map_err(contract)?;
        Ok(result)
    }
}
