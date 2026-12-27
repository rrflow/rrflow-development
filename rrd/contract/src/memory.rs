//! Memories: durable records of one thing worth remembering across sessions.
//!
//! A memory is an engine-owned `rrflow-memory` record. Its body is the text as
//! it was given, kept whole; the engine extracts nothing from it and makes no
//! embedding of it. A memory that stops being true is closed, not deleted: it
//! keeps its body and gains the time it was closed and why. A memory saved to
//! replace another closes the older one in the same commit and names it, so
//! the newer is found first and the older stays readable.

use crate::{
    invalid, validate_sha256, CanonicalId, ContextReadStamp, CorrelationId, ReadEvidence, Result,
    MAX_CONTEXT_STORAGE_KEYS, MAX_ID_BYTES,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Wire version of the memory record. Unknown versions are rejected.
pub const MEMORY_FORMAT_VERSION: u16 = 1;
/// Strict engine-owned record table holding one row per memory.
pub const MEMORY_KIND: &str = "rrflow-memory";
pub const MAX_MEMORY_BODY_BYTES: usize = 16 * 1024;
pub const MAX_MEMORY_SOURCE_BYTES: usize = 1024;
pub const MAX_MEMORY_REASON_BYTES: usize = 1024;
pub const MAX_MEMORY_PAGE: u16 = 256;
pub const MAX_MEMORY_STORAGE_KEYS: u64 = MAX_CONTEXT_STORAGE_KEYS;

/// One governed request to save a memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveMemory {
    pub scope: String,
    /// What the memory is: `fact`, `preference`, `decision`, or any other
    /// identifier the caller's taxonomy uses.
    pub kind: CanonicalId,
    /// The text to remember, kept as given.
    pub body: String,
    /// Where it came from: a file path, a record reference, a session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// When it became true. Omission means the time it is recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub true_from_unix_ms: Option<u64>,
    /// An open memory this one replaces. It is closed in the same commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<CanonicalId>,
}

impl SaveMemory {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        validate_body(&self.body)?;
        validate_line(self.source.as_deref(), MAX_MEMORY_SOURCE_BYTES, "source")?;
        if self.true_from_unix_ms == Some(0) {
            return invalid("memory true_from_unix_ms must be greater than zero");
        }
        Ok(())
    }
}

/// One governed request to close an open memory. The memory is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseMemory {
    pub scope: String,
    pub memory_id: CanonicalId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl CloseMemory {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        validate_line(
            self.reason.as_deref(),
            MAX_MEMORY_REASON_BYTES,
            "close reason",
        )
    }
}

/// The durable memory row. Every field is a typed property of the engine-owned
/// `rrflow-memory` record; nothing is a serialized blob.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoryRecord {
    pub format_version: u16,
    pub memory_id: CanonicalId,
    pub scope: String,
    pub kind: CanonicalId,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The principal that saved it. An engine that does not enforce access
    /// has no principal to name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writer: Option<CanonicalId>,
    pub true_from_unix_ms: u64,
    pub recorded_at_unix_ms: u64,
    /// The memory this one replaced when it was saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<CanonicalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at_unix_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_reason: Option<String>,
    /// The memory that replaced this one, when that is why it closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<CanonicalId>,
    /// The saving caller's replay coordinate. The same key with the same
    /// operation digest returns this memory; a different digest is a conflict.
    pub idempotency_key: CorrelationId,
    pub operation_sha256: String,
    /// Cursor of the memory's first committed version; stable creation order.
    pub memory_cursor: u64,
    /// Cursor of the version this projection was read from.
    pub known_at_cursor: u64,
}

impl MemoryRecord {
    pub const fn is_closed(&self) -> bool {
        self.closed_at_unix_ms.is_some()
    }

    pub fn validate(&self) -> Result<()> {
        if self.format_version != MEMORY_FORMAT_VERSION {
            return invalid(format!(
                "memory format version must be {MEMORY_FORMAT_VERSION}"
            ));
        }
        validate_scope(&self.scope)?;
        validate_body(&self.body)?;
        validate_line(self.source.as_deref(), MAX_MEMORY_SOURCE_BYTES, "source")?;
        validate_line(
            self.closed_reason.as_deref(),
            MAX_MEMORY_REASON_BYTES,
            "close reason",
        )?;
        if self.true_from_unix_ms == 0 || self.recorded_at_unix_ms == 0 {
            return invalid("memory times must be greater than zero");
        }
        validate_sha256(&self.operation_sha256, "memory operation_sha256")?;
        if self.memory_cursor == 0 {
            return invalid("memory cursor coordinates are invalid");
        }
        if self.replaces.as_ref() == Some(&self.memory_id)
            || self.replaced_by.as_ref() == Some(&self.memory_id)
        {
            return invalid("a memory does not replace itself");
        }
        // An open memory has exactly its saving version; closing writes the
        // second and last one.
        match self.closed_at_unix_ms {
            None => {
                if self.closed_reason.is_some()
                    || self.replaced_by.is_some()
                    || self.known_at_cursor != self.memory_cursor
                {
                    return invalid("an open memory has no close fields and one version");
                }
            }
            Some(closed_at) => {
                if closed_at < self.recorded_at_unix_ms
                    || self.known_at_cursor <= self.memory_cursor
                {
                    return invalid("a closed memory closes after it was recorded");
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoryResult {
    pub memory: MemoryRecord,
    pub idempotent_replay: bool,
}

impl MemoryResult {
    pub fn validate(&self) -> Result<()> {
        self.memory.validate()
    }
}

/// Bounded, cursor-ordered page of memories at one read stamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMemories {
    pub scope: String,
    /// Return memories whose first committed version is after this cursor.
    pub after_cursor: u64,
    pub limit: u16,
    pub max_storage_keys: u64,
    /// Only memories of this kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<CanonicalId>,
    /// Closed memories too. Without it only open memories are returned.
    #[serde(default)]
    pub include_closed: bool,
}

impl ListMemories {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        if self.limit == 0 || self.limit > MAX_MEMORY_PAGE {
            return invalid(format!(
                "memory page limit must be in 1..={MAX_MEMORY_PAGE}"
            ));
        }
        validate_storage_keys(self.max_storage_keys)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoryPage {
    pub scope: String,
    pub read: ContextReadStamp,
    pub requested_after_cursor: u64,
    pub memories: Vec<MemoryRecord>,
    /// True when more memories follow the last returned `memory_cursor`.
    pub truncated: bool,
    pub selected_versions: u64,
    pub read_evidence: ReadEvidence,
}

impl MemoryPage {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        self.read.validate()?;
        self.read_evidence.validate()?;
        if self.memories.len() > usize::from(MAX_MEMORY_PAGE) {
            return invalid("memory page exceeds its limit");
        }
        let mut previous = self.requested_after_cursor;
        for memory in &self.memories {
            memory.validate()?;
            if memory.scope != self.scope {
                return invalid("memory page mixes scopes");
            }
            if memory.memory_cursor <= previous || memory.known_at_cursor > self.read.runtime_cursor
            {
                return invalid("memory page is not in ascending memory-cursor order");
            }
            previous = memory.memory_cursor;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadMemory {
    pub scope: String,
    pub memory_id: CanonicalId,
    pub max_storage_keys: u64,
}

impl ReadMemory {
    pub fn validate(&self) -> Result<()> {
        validate_scope(&self.scope)?;
        validate_storage_keys(self.max_storage_keys)
    }
}

/// One memory at one read stamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoryReadResult {
    pub memory: MemoryRecord,
    pub read: ContextReadStamp,
    pub selected_versions: u64,
    pub read_evidence: ReadEvidence,
}

impl MemoryReadResult {
    pub fn validate(&self) -> Result<()> {
        self.memory.validate()?;
        self.read.validate()?;
        self.read_evidence.validate()?;
        if self.memory.known_at_cursor > self.read.runtime_cursor {
            return invalid("memory was read beyond its read stamp");
        }
        Ok(())
    }
}

fn validate_scope(scope: &str) -> Result<()> {
    if scope.is_empty() || scope.len() > MAX_ID_BYTES || scope.as_bytes().contains(&0) {
        return invalid("memory scope is invalid");
    }
    Ok(())
}

fn validate_body(body: &str) -> Result<()> {
    if body.trim().is_empty() || body.len() > MAX_MEMORY_BODY_BYTES || body.contains('\0') {
        return invalid("memory body must be non-empty, within its byte bound, and without NUL");
    }
    Ok(())
}

fn validate_line(value: Option<&str>, bound: usize, name: &str) -> Result<()> {
    if let Some(value) = value {
        if value.trim().is_empty() || value.len() > bound || value.contains(['\0', '\n', '\r']) {
            return invalid(format!(
                "memory {name} must be one non-empty line within its byte bound and without NUL"
            ));
        }
    }
    Ok(())
}

fn validate_storage_keys(max_storage_keys: u64) -> Result<()> {
    if max_storage_keys == 0 || max_storage_keys > MAX_MEMORY_STORAGE_KEYS {
        return invalid(format!(
            "memory max_storage_keys must be in 1..={MAX_MEMORY_STORAGE_KEYS}"
        ));
    }
    Ok(())
}
