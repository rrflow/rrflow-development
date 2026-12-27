//! Memory tools: save, list, read and close a memory through the one engine.
//!
//! Each tool is the engine operation of the same name. Nothing is kept here:
//! the embedded profile calls the installed engine, and the daemon profile
//! calls the running server, which is how several assistants save at once.

use super::{next_coordinate, now, request_options, RuntimeAuthority};
use crate::error::ToolError;
use rrd_client::RequestOptions;
use rrd_contract::{
    CanonicalId, CloseMemory, CorrelationId, ListMemories, ReadMemory, RequestContext, SaveMemory,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const DEFAULT_PAGE: u16 = 64;
const DEFAULT_STORAGE_KEYS: u64 = 100_000;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveInput {
    body: String,
    #[serde(default = "default_kind")]
    kind: CanonicalId,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    true_from_unix_ms: Option<u64>,
    #[serde(default)]
    replaces: Option<CanonicalId>,
    /// Names this save, so sending it again returns the memory already saved.
    #[serde(default)]
    idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListInput {
    #[serde(default)]
    kind: Option<CanonicalId>,
    #[serde(default)]
    include_closed: bool,
    #[serde(default)]
    after_cursor: u64,
    #[serde(default = "default_page")]
    limit: u16,
    #[serde(default = "default_storage_keys")]
    max_storage_keys: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadInput {
    memory_id: CanonicalId,
    #[serde(default = "default_storage_keys")]
    max_storage_keys: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseInput {
    memory_id: CanonicalId,
    #[serde(default)]
    reason: Option<String>,
}

/// One daemon call, made again once on a fresh session when the server says
/// the session is no longer authenticated.
macro_rules! daemon_call {
    ($authority:expr, $method:ident, $request:expr, $options:expr) => {{
        let first = $authority.runtime.block_on($authority.client.$method(
            &$authority.session,
            $request.clone(),
            $options.clone(),
        ));
        match first {
            Err(error) if rrd_client::is_unauthenticated(&error) => {
                $authority
                    .refresh_session()
                    .map_err(|error| ToolError::Session(error.to_string()))?;
                $authority.runtime.block_on($authority.client.$method(
                    &$authority.session,
                    $request,
                    $options,
                ))
            }
            result => result,
        }
    }};
}

impl RuntimeAuthority {
    pub(crate) fn save_memory(&mut self, arguments: &Value) -> Result<String, ToolError> {
        let input: SaveInput = serde_json::from_value(arguments.clone())?;
        let coordinate = next_coordinate();
        let key = input
            .idempotency_key
            .unwrap_or_else(|| format!("idempotency-{coordinate}"));
        let request = SaveMemory {
            scope: self.scope(),
            kind: input.kind,
            body: input.body,
            source: input.source,
            true_from_unix_ms: input.true_from_unix_ms,
            replaces: input.replaces,
        };
        match self {
            Self::Embedded { engine, session } => {
                let context = request_context(&coordinate, Some(key))?;
                text(&engine.save_memory(
                    &session.session_id,
                    &session.token,
                    &request,
                    &context,
                    now(),
                )?)
            }
            Self::Daemon(authority) => {
                let options = RequestOptions::mutation(
                    &format!("request-{coordinate}"),
                    &format!("operation-{coordinate}"),
                    &key,
                )?;
                text(&daemon_call!(authority, save_memory, request, options)?)
            }
        }
    }

    pub(crate) fn close_memory(&mut self, arguments: &Value) -> Result<String, ToolError> {
        let input: CloseInput = serde_json::from_value(arguments.clone())?;
        let request = CloseMemory {
            scope: self.scope(),
            memory_id: input.memory_id,
            reason: input.reason,
        };
        match self {
            Self::Embedded { engine, session } => {
                let context = request_context(&next_coordinate(), None)?;
                text(&engine.close_memory(
                    &session.session_id,
                    &session.token,
                    &request,
                    &context,
                    now(),
                )?)
            }
            Self::Daemon(authority) => {
                let options = request_options(true)?;
                text(&daemon_call!(authority, close_memory, request, options)?)
            }
        }
    }

    pub(crate) fn list_memories(&mut self, arguments: &Value) -> Result<String, ToolError> {
        let input: ListInput = serde_json::from_value(arguments.clone())?;
        let request = ListMemories {
            scope: self.scope(),
            after_cursor: input.after_cursor,
            limit: input.limit,
            max_storage_keys: input.max_storage_keys,
            kind: input.kind,
            include_closed: input.include_closed,
        };
        match self {
            Self::Embedded { engine, session } => {
                let context = request_context(&next_coordinate(), None)?;
                text(&engine.list_memories(
                    &session.session_id,
                    &session.token,
                    &request,
                    &context,
                    now(),
                )?)
            }
            Self::Daemon(authority) => {
                let options = request_options(false)?;
                text(&daemon_call!(authority, list_memories, request, options)?)
            }
        }
    }

    pub(crate) fn read_memory(&mut self, arguments: &Value) -> Result<String, ToolError> {
        let input: ReadInput = serde_json::from_value(arguments.clone())?;
        let request = ReadMemory {
            scope: self.scope(),
            memory_id: input.memory_id,
            max_storage_keys: input.max_storage_keys,
        };
        match self {
            Self::Embedded { engine, session } => {
                let context = request_context(&next_coordinate(), None)?;
                text(&engine.read_memory(
                    &session.session_id,
                    &session.token,
                    &request,
                    &context,
                    now(),
                )?)
            }
            Self::Daemon(authority) => {
                let options = request_options(false)?;
                text(&daemon_call!(authority, read_memory, request, options)?)
            }
        }
    }

    /// The one scope this server reads and writes: its engine's own instance.
    fn scope(&self) -> String {
        match self {
            Self::Embedded { engine, .. } => format!("instance:{}", engine.instance_id()),
            Self::Daemon(authority) => authority.scope.clone(),
        }
    }
}

/// How the installed engine is told which request this is.
fn request_context(coordinate: &str, key: Option<String>) -> Result<RequestContext, ToolError> {
    Ok(RequestContext {
        request_id: CorrelationId::new(format!("request-{coordinate}"))?,
        operation_id: CorrelationId::new(format!("operation-{coordinate}"))?,
        idempotency_key: key.map(CorrelationId::new).transpose()?,
        deadline_unix_ms: None,
    })
}

/// The four memory tools as an assistant sees them.
pub(crate) fn tools() -> Vec<Value> {
    let id = json!({"type":"string","minLength":1,"maxLength":128});
    let keys =
        json!({"type":"integer","minimum":1,"maximum":1_000_000,"default":DEFAULT_STORAGE_KEYS});
    vec![
        json!({
            "name":"rrflow_memory_save",
            "description":"Save one memory in the RRD engine, kept as given. Pass replaces to close an older memory in the same commit. Pass idempotency_key to make a repeated save return the memory already saved.",
            "inputSchema":{
                "type":"object",
                "additionalProperties":false,
                "required":["body"],
                "properties":{
                    "body":{"type":"string","minLength":1,"maxLength":16384},
                    "kind":{"type":"string","default":"note"},
                    "source":{"type":"string","maxLength":1024},
                    "true_from_unix_ms":{"type":"integer","minimum":1},
                    "replaces":id,
                    "idempotency_key":{"type":"string","minLength":1,"maxLength":128}
                }
            },
            "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":false}
        }),
        json!({
            "name":"rrflow_memory_list",
            "description":"List memories in the order they were saved. Open memories only, unless include_closed is set; kind narrows the list.",
            "inputSchema":{
                "type":"object",
                "additionalProperties":false,
                "properties":{
                    "kind":{"type":"string"},
                    "include_closed":{"type":"boolean","default":false},
                    "after_cursor":{"type":"integer","minimum":0,"default":0},
                    "limit":{"type":"integer","minimum":1,"maximum":256,"default":DEFAULT_PAGE},
                    "max_storage_keys":keys
                }
            },
            "annotations":{"readOnlyHint":true,"destructiveHint":false}
        }),
        json!({
            "name":"rrflow_memory_read",
            "description":"Read one memory, open or closed, by its id.",
            "inputSchema":{
                "type":"object",
                "additionalProperties":false,
                "required":["memory_id"],
                "properties":{"memory_id":id,"max_storage_keys":keys}
            },
            "annotations":{"readOnlyHint":true,"destructiveHint":false}
        }),
        json!({
            "name":"rrflow_memory_close",
            "description":"Close an open memory. It is kept and stays readable; it leaves the list of open memories.",
            "inputSchema":{
                "type":"object",
                "additionalProperties":false,
                "required":["memory_id"],
                "properties":{"memory_id":id,"reason":{"type":"string","maxLength":1024}}
            },
            "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true}
        }),
    ]
}

fn text(value: &impl Serialize) -> Result<String, ToolError> {
    Ok(serde_json::to_string(value)?)
}

fn default_kind() -> CanonicalId {
    CanonicalId::new("note").expect("note is a canonical id")
}

const fn default_page() -> u16 {
    DEFAULT_PAGE
}

const fn default_storage_keys() -> u64 {
    DEFAULT_STORAGE_KEYS
}
