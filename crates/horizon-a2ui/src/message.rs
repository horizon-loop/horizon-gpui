//! Wire messages. Agent → renderer envelopes are parsed from JSON by hand so errors name the offending field;
//! renderer → agent messages serialize to the `renderer_to_agent.json` shape with [`RendererMessage::to_json`].

use serde_json::{Map, Value, json};

use crate::catalog::is_identifier;
use crate::error::{A2uiError, Result};

pub const VERSION: &str = "1.0";

/// One agent → renderer message.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentMessage {
    CreateSurface(CreateSurface),
    UpdateComponents { surface_id: String, components: Vec<Value> },
    UpdateDataModel { surface_id: String, path: String, value: Value },
    DeleteSurface { surface_id: String },
    CallRendererFunction(CallRendererFunction),
    AgentFunctionResponse(FunctionResponse),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateSurface {
    pub surface_id: String,
    pub catalog_id: Option<String>,
    pub send_data_model: bool,
    pub components: Vec<Value>,
    pub data_model: Option<Value>,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CallRendererFunction {
    pub surface_id: Option<String>,
    pub function_call_id: String,
    /// `{"@call", "catalogId", "args"}`.
    pub call: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionResponse {
    pub function_call_id: String,
    pub outcome: std::result::Result<Value, FunctionError>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionError {
    pub code: String,
    pub message: String,
}

const MESSAGE_KEYS: [&str; 6] = [
    "createSurface",
    "updateComponents",
    "updateDataModel",
    "deleteSurface",
    "callRendererFunction",
    "agentFunctionResponse",
];
const LEGACY_KEYS: [&str; 4] = ["beginRendering", "surfaceUpdate", "dataModelUpdate", "deleteSurface"];

impl AgentMessage {
    /// Parses one envelope `{"version": "1.0", "<type>": {...}}`.
    pub fn from_json(envelope: &Value) -> Result<AgentMessage> {
        let object = envelope.as_object().ok_or_else(|| A2uiError::parse("A message must be a JSON object"))?;
        match object.get("version") {
            None => return Err(A2uiError::validation("Missing required version field")),
            Some(Value::String(version)) if version == VERSION => {}
            Some(other) => {
                let version = other.as_str().map_or_else(|| other.to_string(), str::to_owned);
                return Err(A2uiError::validation(format!("Unsupported protocol version '{version}'")));
            }
        }
        let present: Vec<&str> = MESSAGE_KEYS.into_iter().filter(|key| object.contains_key(*key)).collect();
        if present.len() > 1 {
            return Err(A2uiError::validation("Message contains multiple conflicting update actions"));
        }
        let Some(&kind) = present.first() else {
            if let Some(legacy) = LEGACY_KEYS.into_iter().find(|key| object.contains_key(*key)) {
                let message = format!("action '{legacy}' is not supported in protocol version {VERSION}");
                return Err(A2uiError::validation(message));
            }
            return Err(A2uiError::validation("Message has no known message type"));
        };
        if let Some(extra) = object.keys().find(|key| *key != "version" && *key != kind) {
            return Err(A2uiError::validation(format!("Unknown message field '{extra}'")));
        }
        let body =
            object[kind].as_object().ok_or_else(|| A2uiError::validation(format!("{kind} must be an object")))?;
        parse_body(kind, body).map_err(|error| {
            if matches!(kind, "callRendererFunction" | "agentFunctionResponse") || error.function_call_id.is_some() {
                return error;
            }
            error.with_surface(body.get("surfaceId").and_then(Value::as_str).unwrap_or_default())
        })
    }

    pub fn surface_id(&self) -> Option<&str> {
        match self {
            AgentMessage::CreateSurface(create) => Some(&create.surface_id),
            AgentMessage::UpdateComponents { surface_id, .. }
            | AgentMessage::UpdateDataModel { surface_id, .. }
            | AgentMessage::DeleteSurface { surface_id } => Some(surface_id),
            AgentMessage::CallRendererFunction(call) => call.surface_id.as_deref(),
            AgentMessage::AgentFunctionResponse(_) => None,
        }
    }
}

fn parse_body(kind: &str, body: &Map<String, Value>) -> Result<AgentMessage> {
    let invalid = |field: &str, message: String| A2uiError::validation(message).with_path(format!("/{field}"));
    let message = match kind {
        "createSurface" => {
            allow_keys(
                body,
                kind,
                &["surfaceId", "catalogId", "sendDataModel", "components", "dataModel", "metadata"],
            )?;
            let metadata = body.get("metadata").cloned();
            if let Some(metadata) = &metadata {
                check_metadata(metadata, "metadata").map_err(|error| error.with_path("/metadata"))?;
            }
            AgentMessage::CreateSurface(CreateSurface {
                surface_id: surface_id(body)?,
                catalog_id: optional_string(body, "catalogId")?,
                send_data_model: match body.get("sendDataModel") {
                    None => false,
                    Some(Value::Bool(value)) => *value,
                    Some(_) => return Err(invalid("sendDataModel", "sendDataModel must be a boolean".into())),
                },
                components: match body.get("components") {
                    None => Vec::new(),
                    Some(Value::Array(components)) => components.clone(),
                    Some(_) => return Err(invalid("components", "components must be an array".into())),
                },
                data_model: match body.get("dataModel") {
                    None => None,
                    Some(model @ Value::Object(_)) => Some(model.clone()),
                    Some(_) => return Err(invalid("dataModel", "dataModel must be an object".into())),
                },
                metadata,
            })
        }
        "updateComponents" => {
            allow_keys(body, kind, &["surfaceId", "components"])?;
            let Some(Value::Array(components)) = body.get("components") else {
                return Err(invalid("components", "updateComponents.components must be an array".into()));
            };
            AgentMessage::UpdateComponents { surface_id: surface_id(body)?, components: components.clone() }
        }
        "updateDataModel" => {
            allow_keys(body, kind, &["surfaceId", "path", "value"])?;
            let surface_id = surface_id(body)?;
            let path = optional_string(body, "path")?.unwrap_or_else(|| "/".to_owned());
            if !path.is_empty() && !path.starts_with('/') {
                return Err(invalid("path", format!("updateDataModel.path must be a JSON Pointer, got '{path}'")));
            }
            AgentMessage::UpdateDataModel { surface_id, path, value: body.get("value").cloned().unwrap_or(Value::Null) }
        }
        "deleteSurface" => {
            allow_keys(body, kind, &["surfaceId"])?;
            AgentMessage::DeleteSurface { surface_id: surface_id(body)? }
        }
        "callRendererFunction" => {
            let function_call_id = required_string(body, "functionCallId")?;
            let reject = |field: &str, message: &str| {
                invalid(field, message.to_owned())
                    .with_code(crate::error::code::INVALID_FUNCTION_CALL)
                    .with_call(&function_call_id)
            };
            allow_keys(body, kind, &["surfaceId", "functionCallId", "callFunction"])
                .map_err(|error| reject("", &error.message))?;
            let Some(call) = body.get("callFunction").and_then(Value::as_object) else {
                return Err(reject("callFunction", "callRendererFunction.callFunction must be an object"));
            };
            if !call.get("@call").is_some_and(Value::is_string) {
                return Err(reject("callFunction/@call", "callFunction.@call must be a string"));
            }
            if !call.get("catalogId").is_some_and(Value::is_string) {
                return Err(reject("callFunction/catalogId", "callFunction.catalogId is required"));
            }
            if call.get("args").is_some_and(|args| !args.is_object()) {
                return Err(reject("callFunction/args", "callFunction.args must be an object"));
            }
            AgentMessage::CallRendererFunction(CallRendererFunction {
                surface_id: optional_string(body, "surfaceId").map_err(|error| error.with_call(&function_call_id))?,
                function_call_id: function_call_id.clone(),
                call: Value::Object(call.clone()),
            })
        }
        _ => AgentMessage::AgentFunctionResponse(FunctionResponse::from_json(body)?),
    };
    Ok(message)
}

impl FunctionResponse {
    fn from_json(body: &Map<String, Value>) -> Result<FunctionResponse> {
        allow_keys(body, "agentFunctionResponse", &["functionCallId", "value", "error"])?;
        let function_call_id = required_string(body, "functionCallId")?;
        let outcome = match (body.get("value"), body.get("error")) {
            (Some(value), None) => Ok(value.clone()),
            (None, Some(error)) => Err(FunctionError {
                code: error.get("code").and_then(Value::as_str).unwrap_or("EXECUTION_ERROR").to_owned(),
                message: error.get("message").and_then(Value::as_str).unwrap_or_default().to_owned(),
            }),
            _ => {
                let message = "agentFunctionResponse needs exactly one of value and error";
                return Err(A2uiError::validation(message).with_call(function_call_id));
            }
        };
        Ok(FunctionResponse { function_call_id, outcome })
    }
}

fn allow_keys(body: &Map<String, Value>, kind: &str, allowed: &[&str]) -> Result<()> {
    if kind == "createSurface" && body.contains_key("theme") {
        return Err(A2uiError::validation("createSurface.theme was removed in protocol version 1.0"));
    }
    match body.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(A2uiError::validation(format!("Unknown field '{key}' in {kind}"))),
        None => Ok(()),
    }
}

fn surface_id(body: &Map<String, Value>) -> Result<String> {
    match body.get("surfaceId") {
        Some(Value::String(id)) => Ok(id.clone()),
        Some(_) => Err(A2uiError::validation("surfaceId must be a string").with_path("/surfaceId")),
        None => Err(A2uiError::validation("surfaceId is required").with_path("/surfaceId")),
    }
}

fn required_string(body: &Map<String, Value>, key: &str) -> Result<String> {
    optional_string(body, key)?
        .ok_or_else(|| A2uiError::validation(format!("{key} is required")).with_path(format!("/{key}")))
}

fn optional_string(body: &Map<String, Value>, key: &str) -> Result<Option<String>> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(A2uiError::validation(format!("{key} must be a string")).with_path(format!("/{key}"))),
    }
}

/// `metadata` holds only `extensions`, whose keys are UAX #31 identifiers.
pub fn check_metadata(metadata: &Value, at: &str) -> Result<()> {
    let object = metadata.as_object().ok_or_else(|| A2uiError::validation(format!("{at} must be an object")))?;
    if let Some(key) = object.keys().find(|key| *key != "extensions") {
        return Err(A2uiError::validation(format!("{at} may only hold 'extensions', found '{key}'")));
    }
    if let Some(extensions) = object.get("extensions") {
        let extensions = extensions
            .as_object()
            .ok_or_else(|| A2uiError::validation(format!("{at}.extensions must be an object")))?;
        if let Some(key) = extensions.keys().find(|key| !is_identifier(key)) {
            return Err(A2uiError::validation(format!(
                "Extension key '{key}' in {at} is not a valid UAX #31 identifier"
            )));
        }
    }
    Ok(())
}

/// A user action sent to the agent.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionEvent {
    pub name: String,
    pub surface_id: String,
    pub source_component_id: String,
    /// ISO 8601, UTC.
    pub timestamp: String,
    pub user_message: Option<String>,
    pub context: Map<String, Value>,
    pub metadata: Option<Value>,
}

/// One renderer → agent message.
#[derive(Clone, Debug, PartialEq)]
pub enum RendererMessage {
    Action(ActionEvent),
    CallAgentFunction { surface_id: String, function_call_id: String, call: Value },
    RendererFunctionResponse { function_call_id: String, outcome: std::result::Result<Value, FunctionError> },
    Error(A2uiError),
}

impl RendererMessage {
    pub fn to_json(&self) -> Value {
        let body = match self {
            RendererMessage::Action(action) => {
                let mut body = Map::new();
                body.insert("name".into(), action.name.clone().into());
                body.insert("surfaceId".into(), action.surface_id.clone().into());
                body.insert("sourceComponentId".into(), action.source_component_id.clone().into());
                body.insert("timestamp".into(), action.timestamp.clone().into());
                if let Some(message) = &action.user_message {
                    body.insert("userMessage".into(), message.clone().into());
                }
                body.insert("context".into(), Value::Object(action.context.clone()));
                if let Some(metadata) = &action.metadata {
                    body.insert("metadata".into(), metadata.clone());
                }
                json!({ "action": body })
            }
            RendererMessage::CallAgentFunction { surface_id, function_call_id, call } => json!({
                "callAgentFunction": { "surfaceId": surface_id, "functionCallId": function_call_id, "callFunction": call }
            }),
            RendererMessage::RendererFunctionResponse { function_call_id, outcome } => match outcome {
                Ok(value) => {
                    json!({ "rendererFunctionResponse": { "functionCallId": function_call_id, "value": value } })
                }
                Err(error) => json!({ "rendererFunctionResponse": {
                    "functionCallId": function_call_id,
                    "error": { "code": error.code, "message": error.message },
                } }),
            },
            RendererMessage::Error(error) => json!({ "error": error.to_wire() }),
        };
        let mut envelope = Map::new();
        envelope.insert("version".into(), VERSION.into());
        envelope.extend(body.as_object().expect("object").clone());
        Value::Object(envelope)
    }
}

/// The current UTC time as ISO 8601 with milliseconds.
pub fn now_iso8601() -> String {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let millis = elapsed.as_millis() as i64;
    let (days, ms_of_day) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    let (year, month, day) = crate::functions::civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        ms_of_day / 3_600_000,
        ms_of_day / 60_000 % 60,
        ms_of_day / 1000 % 60,
        ms_of_day % 1000
    )
}
