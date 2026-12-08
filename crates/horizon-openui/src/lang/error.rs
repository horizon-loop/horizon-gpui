//! Errors for the model (lang-core `OpenUIError`): structured so a correction loop can send them back.

use serde_json::{Value as Json, json};

/// Where an error came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorSource {
    Parser,
    Runtime,
    Query,
    Mutation,
}

impl ErrorSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorSource::Parser => "parser",
            ErrorSource::Runtime => "runtime",
            ErrorSource::Query => "query",
            ErrorSource::Mutation => "mutation",
        }
    }
}

/// A machine-readable error code (lang-core `OpenUIErrorCode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    MissingRequired,
    NullRequired,
    UnknownComponent,
    InlineReserved,
    ExcessArgs,
    TypeMismatch,
    UnknownFunction,
    QueryCycle,
    NoRoot,
    RuntimeError,
    RenderError,
    ParseException,
    ParseFailed,
    ToolNotFound,
    ToolError,
    McpError,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::MissingRequired => "missing-required",
            ErrorCode::NullRequired => "null-required",
            ErrorCode::UnknownComponent => "unknown-component",
            ErrorCode::InlineReserved => "inline-reserved",
            ErrorCode::ExcessArgs => "excess-args",
            ErrorCode::TypeMismatch => "type-mismatch",
            ErrorCode::UnknownFunction => "unknown-function",
            ErrorCode::QueryCycle => "query-cycle",
            ErrorCode::NoRoot => "no-root",
            ErrorCode::RuntimeError => "runtime-error",
            ErrorCode::RenderError => "render-error",
            ErrorCode::ParseException => "parse-exception",
            ErrorCode::ParseFailed => "parse-failed",
            ErrorCode::ToolNotFound => "tool-not-found",
            ErrorCode::ToolError => "tool-error",
            ErrorCode::McpError => "mcp-error",
        }
    }
}

/// One error: what went wrong, where, and how the model can fix it.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenUiError {
    pub source: ErrorSource,
    pub code: ErrorCode,
    /// Text for the model.
    pub message: String,
    /// The statement to patch.
    pub statement_id: Option<String>,
    pub component: Option<String>,
    /// The prop's JSON pointer (`/title`).
    pub path: Option<String>,
    /// A query's or mutation's tool.
    pub tool_name: Option<String>,
    pub hint: Option<String>,
    /// The program still renders (the `no-root` fallback).
    pub warning: bool,
}

impl OpenUiError {
    pub fn new(source: ErrorSource, code: ErrorCode, message: impl Into<String>) -> Self {
        OpenUiError {
            source,
            code,
            message: message.into(),
            statement_id: None,
            component: None,
            path: None,
            tool_name: None,
            hint: None,
            warning: false,
        }
    }

    /// The error as lang-core's JSON object.
    pub fn to_json(&self) -> Json {
        let mut o = json!({ "source": self.source.as_str(), "code": self.code.as_str(), "message": self.message });
        for (key, value) in [
            ("statementId", &self.statement_id),
            ("component", &self.component),
            ("path", &self.path),
            ("toolName", &self.tool_name),
            ("hint", &self.hint),
        ] {
            if let Some(value) = value {
                o[key] = Json::String(value.clone());
            }
        }
        if self.warning {
            o["severity"] = Json::String("warning".into());
        }
        o
    }
}

impl std::fmt::Display for OpenUiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}: {}", self.source.as_str(), self.code.as_str(), self.message)
    }
}
