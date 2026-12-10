//! The versioned JSON command protocol: requests, responses and errors.
//!
//! A request is one JSON object `{"cmd": "<name>", ...params}` with an
//! optional `"id"` (echoed back) and optional `"v"` (protocol version the
//! client was written for). A response is always one JSON object:
//!
//! ```json
//! {"ok": true,  "id": 7, "result": {...}, "changes": {...}}
//! {"ok": false, "id": 7, "error": {"code": "not_found", "message": "...", "hint": "..."}}
//! ```

pub mod args;
pub mod command;
mod params_doc;
mod params_face;
mod params_hole;
mod params_mech;
mod params_model;
mod params_parts;
mod params_query;

pub use command::Command;

use serde::Serialize;
use serde_json::{json, Value};

/// Protocol version. Bumped when commands change incompatibly.
pub const PROTOCOL_VERSION: u32 = 1;

/// Machine-readable error category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Malformed JSON, unknown command, unknown/missing field, wrong type.
    BadRequest,
    /// A referenced feature/body/face/edge/sketch/variable does not exist.
    NotFound,
    /// A value is out of range, an expression does not evaluate, a selector is ambiguous.
    InvalidValue,
    /// The change was applied to the model but the feature failed to regenerate (and was undone).
    FeatureFailed,
    /// File could not be read/written.
    Io,
    /// Not supported in this context (e.g. replacing the document over the live link).
    Unsupported,
    /// The GUI is busy (a dialog or sketch is open) — retry later.
    Busy,
    /// Bug: the command panicked; the document was left unchanged where possible.
    Internal,
}

/// A structured, actionable error.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CmdError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl CmdError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        CmdError { code, message: message.into(), hint: None }
    }
    pub fn bad(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidValue, message)
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Io, message)
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl std::fmt::Display for CmdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)?;
        if let Some(h) = &self.hint {
            write!(f, " (hint: {h})")?;
        }
        Ok(())
    }
}

pub type CmdResult<T> = Result<T, CmdError>;

/// Successful command output: the result plus model changes it caused.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub result: Value,
    /// Regeneration errors/warnings that appeared because of this command.
    pub changes: Option<Value>,
}

impl Outcome {
    pub fn new(result: Value) -> Self {
        Outcome { result, changes: None }
    }
}

/// Build the response object for a command result.
pub fn response(id: Option<&Value>, r: CmdResult<Outcome>) -> Value {
    let mut v = match r {
        Ok(o) => {
            let mut v = json!({"ok": true, "result": o.result});
            if let Some(c) = o.changes {
                v["changes"] = c;
            }
            v
        }
        Err(e) => json!({"ok": false, "error": e}),
    };
    if let Some(id) = id {
        v["id"] = id.clone();
    }
    v
}

/// Split a raw request into (id, command). Errors are already actionable.
pub fn parse_request(raw: &Value) -> (Option<Value>, CmdResult<Command>) {
    let Some(obj) = raw.as_object() else {
        return (None, Err(CmdError::bad("a request must be a JSON object like {\"cmd\": \"info\"}")));
    };
    let id = obj.get("id").cloned();
    let mut rest = obj.clone();
    rest.remove("id");
    if let Some(v) = rest.remove("v") {
        match v.as_u64() {
            Some(n) if n as u32 > PROTOCOL_VERSION => {
                return (id, Err(CmdError::new(ErrorCode::Unsupported, format!("protocol version {n} is newer than this program's ({PROTOCOL_VERSION})"))));
            }
            Some(_) => {}
            None => return (id, Err(CmdError::bad("\"v\" must be an integer protocol version"))),
        }
    }
    let Some(name) = rest.get("cmd").and_then(|c| c.as_str()).map(str::to_string) else {
        return (id, Err(CmdError::bad("missing \"cmd\" (the command name)").with_hint("call {\"cmd\":\"describe_schema\"} to list commands")));
    };
    match serde_json::from_value::<Command>(Value::Object(rest)) {
        Ok(c) => (id, Ok(c)),
        Err(e) => (id, Err(decode_error(&name, &e.to_string()))),
    }
}

fn decode_error(name: &str, msg: &str) -> CmdError {
    if msg.contains("unknown variant") && !crate::schema::command_names().contains(&name) {
        let hint = match crate::schema::closest_command(name) {
            Some(c) => format!("did you mean \"{c}\"? Call {{\"cmd\":\"describe_schema\"}} for the full list"),
            None => "call {\"cmd\":\"describe_schema\"} for the full list".into(),
        };
        return CmdError::bad(format!("unknown command \"{name}\"")).with_hint(hint);
    }
    CmdError::bad(format!("invalid parameters for \"{name}\": {msg}"))
        .with_hint(format!("call {{\"cmd\":\"describe_schema\",\"command\":\"{name}\"}} to see the expected parameters"))
}
