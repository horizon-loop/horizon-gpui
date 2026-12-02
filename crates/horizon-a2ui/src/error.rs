//! Errors: one type with a category (what went wrong, for the host and tests) and the wire `code` the renderer
//! reports to the agent in an `error` message (`VALIDATION_FAILED`, `INTEGRITY_ERROR`, ...).

use std::fmt;

use serde_json::{Map, Value};

/// The error categories of the A2UI SDKs (`A2uiParseError`, `A2uiValidationError`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// Malformed JSON or a message that is not an A2UI envelope.
    Parse,
    /// A message that names an unknown component or property, misses a required field, or breaks a catalog rule.
    Validation,
    /// Surface lifecycle faults: duplicate `createSurface`, updates to an unknown surface, duplicate ids.
    Integrity,
    /// Component graph cycles or nesting past the depth limit.
    Recursion,
    /// A catalog that cannot be found or resolved.
    Catalog,
    /// An invalid JSON Pointer or a write the data model refuses.
    Data,
    /// A template or function call that does not parse or cannot be evaluated.
    Expression,
    /// A renderer function that ran and failed.
    Execution,
}

/// Wire codes sent to the agent in `error` and `rendererFunctionResponse.error`.
pub mod code {
    pub const VALIDATION_FAILED: &str = "VALIDATION_FAILED";
    pub const INTEGRITY_ERROR: &str = "INTEGRITY_ERROR";
    pub const CATALOG_NOT_FOUND: &str = "CATALOG_NOT_FOUND";
    pub const EXPRESSION_ERROR: &str = "EXPRESSION_ERROR";
    pub const EXECUTION_ERROR: &str = "EXECUTION_ERROR";
    pub const INVALID_FUNCTION_CALL: &str = "INVALID_FUNCTION_CALL";
    pub const UNALLOWED_PARENT: &str = "UNALLOWED_PARENT";
    pub const UNALLOWED_CHILD: &str = "UNALLOWED_CHILD";
    pub const INVALID_ACTION: &str = "INVALID_ACTION";
    pub const DATA_ERROR: &str = "DATA_ERROR";
    pub const RECURSION_LIMIT_EXCEEDED: &str = "RECURSION_LIMIT_EXCEEDED";
}

#[derive(Clone, Debug, PartialEq)]
pub struct A2uiError {
    pub kind: ErrorKind,
    /// Wire code (see [`code`]).
    pub code: &'static str,
    pub message: String,
    pub surface_id: Option<String>,
    /// JSON Pointer into the offending message (`/components/0/text`).
    pub path: Option<String>,
    pub function_call_id: Option<String>,
}

impl A2uiError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        let code = match kind {
            ErrorKind::Integrity => code::INTEGRITY_ERROR,
            ErrorKind::Recursion => code::RECURSION_LIMIT_EXCEEDED,
            ErrorKind::Catalog => code::CATALOG_NOT_FOUND,
            ErrorKind::Data => code::DATA_ERROR,
            ErrorKind::Expression => code::EXPRESSION_ERROR,
            ErrorKind::Execution => code::EXECUTION_ERROR,
            ErrorKind::Parse | ErrorKind::Validation => code::VALIDATION_FAILED,
        };
        A2uiError { kind, code, message: message.into(), surface_id: None, path: None, function_call_id: None }
    }

    pub fn parse(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Parse, message)
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Validation, message)
    }

    pub fn integrity(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Integrity, message)
    }

    pub fn recursion(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Recursion, message)
    }

    pub fn catalog(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Catalog, message)
    }

    pub fn data(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Data, message)
    }

    pub fn expression(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Expression, message)
    }

    pub fn execution(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Execution, message)
    }

    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }

    pub fn with_surface(mut self, surface_id: impl Into<String>) -> Self {
        self.surface_id.get_or_insert_with(|| surface_id.into());
        self
    }

    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path.get_or_insert_with(|| path.into());
        self
    }

    pub fn with_call(mut self, function_call_id: impl Into<String>) -> Self {
        self.function_call_id = Some(function_call_id.into());
        self
    }

    /// The `error` payload of a renderer-to-agent message: `{code, message, surfaceId?, functionCallId?, path?}`.
    /// `surfaceId` and `functionCallId` are mutually exclusive on the wire; the call id wins.
    pub fn to_wire(&self) -> Value {
        let mut error = Map::new();
        error.insert("code".into(), self.code.into());
        if let Some(call) = &self.function_call_id {
            error.insert("functionCallId".into(), call.clone().into());
        } else if let Some(surface) = &self.surface_id {
            error.insert("surfaceId".into(), surface.clone().into());
        }
        if let Some(path) = &self.path {
            error.insert("path".into(), path.clone().into());
        }
        error.insert("message".into(), self.message.clone().into());
        Value::Object(error)
    }
}

impl fmt::Display for A2uiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} ({}): {}", self.kind, self.code, self.message)
    }
}

impl std::error::Error for A2uiError {}

pub type Result<T, E = A2uiError> = std::result::Result<T, E>;
