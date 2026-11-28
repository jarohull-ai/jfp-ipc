//! Engine-side validation of untrusted `response` frames.
//!
//! The JSON Schema checks structure. This module checks what a schema cannot:
//! call provenance, trace registry membership, reference format, duplicate
//! keys, size and depth limits, and the rules that tie execution status to
//! content status. The engine owns the final decision.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::detector::{Detector, KeywordDetector};
use crate::error::ContractError;
use crate::quarantine::{AuditRecord, QuarantineStore, SignalSource};
use crate::types::{BlockReason, ContentStatus, ExecutionStatus, Response, PROTOCOL};

/// Size and depth limits applied before parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_depth: usize,
    pub max_result_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024,
            max_depth: 32,
            max_result_bytes: 32 * 1024,
        }
    }
}

/// Outcome recorded by the engine for one tool trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceOutcome {
    Ok,
    Failed,
}

/// Trace references the engine issued for the active invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceRegistry {
    call_id: String,
    traces: HashMap<String, TraceOutcome>,
}

impl TraceRegistry {
    /// Builds a registry for `call_id` from explicit trace outcomes.
    pub fn new(call_id: impl Into<String>, traces: HashMap<String, TraceOutcome>) -> Self {
        Self {
            call_id: call_id.into(),
            traces,
        }
    }

    /// Builds a registry from a JSON object such as
    /// `{"tr-1": "ok", "tr-2": "failed"}`.
    pub fn from_json(call_id: &str, json: &str) -> Result<Self, ContractError> {
        validate_ref(call_id)
            .map_err(|_| ContractError::Registry("call_id has an invalid format".into()))?;
        let traces: HashMap<String, TraceOutcome> =
            serde_json::from_str(json).map_err(|e| ContractError::Registry(e.to_string()))?;
        for trace_ref in traces.keys() {
            validate_ref(trace_ref)?;
        }
        Ok(Self::new(call_id, traces))
    }

    /// The invocation this registry belongs to.
    pub fn call_id(&self) -> &str {
        &self.call_id
    }
}

/// Result of processing one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The frame passed every check. The engine may act on it.
    Accepted(Response),
    /// The frame was quarantined, either because the model reported a
    /// suspected injection or because the engine's detector flagged the
    /// result. Only the audit record is returned. The result is not.
    Quarantined(AuditRecord),
}

/// Validates a frame with the built-in [`KeywordDetector`] and quarantines
/// any suspected injection.
pub fn process_frame(
    raw: &[u8],
    registry: &TraceRegistry,
    limits: Limits,
    store: &mut QuarantineStore,
) -> Result<Verdict, ContractError> {
    process_frame_with(raw, registry, limits, store, &KeywordDetector::default())
}

/// Validates a frame and quarantines it if the model reported a suspected
/// injection or `detector` flags its result.
///
/// Malformed frames return `Err` and are never quarantined, so the store
/// only holds frames that passed the contract.
pub fn process_frame_with(
    raw: &[u8],
    registry: &TraceRegistry,
    limits: Limits,
    store: &mut QuarantineStore,
    detector: &dyn Detector,
) -> Result<Verdict, ContractError> {
    let response = validate_frame(raw, registry, limits)?;
    if response.block_reason == Some(BlockReason::SuspectedPromptInjection) {
        let record = store.quarantine(&response.call_id, raw, SignalSource::ModelReport);
        return Ok(Verdict::Quarantined(record));
    }
    if let Some(result) = &response.result {
        if detector.is_suspicious(result) {
            let record = store.quarantine(&response.call_id, raw, SignalSource::EngineDetector);
            return Ok(Verdict::Quarantined(record));
        }
    }
    Ok(Verdict::Accepted(response))
}

/// Strips one Markdown code fence around the model output, as models often
/// wrap JSON in ```` ```json ... ``` ````. Text outside the fence is rejected.
/// Input without a fence is returned unchanged.
pub fn strip_code_fence(raw: &[u8]) -> Result<&[u8], ContractError> {
    let text = std::str::from_utf8(raw).map_err(|_| ContractError::InvalidUtf8)?;
    let trimmed = text.trim();
    let Some(after_open) = trimmed.strip_prefix("```") else {
        return Ok(raw);
    };
    // The opening line may name a language, for example "```json".
    let (tag, body) = after_open.split_once('\n').ok_or(ContractError::BadFence)?;
    let tag = tag.trim();
    if !(tag.is_empty() || tag.eq_ignore_ascii_case("json")) {
        return Err(ContractError::BadFence);
    }
    let inner = body
        .trim_end()
        .strip_suffix("```")
        .ok_or(ContractError::BadFence)?;
    if inner.contains("```") {
        return Err(ContractError::BadFence);
    }
    Ok(inner.trim().as_bytes())
}

/// Parses and validates one frame. Does not quarantine.
pub fn validate_frame(
    raw: &[u8],
    registry: &TraceRegistry,
    limits: Limits,
) -> Result<Response, ContractError> {
    if raw.len() > limits.max_bytes {
        return Err(ContractError::TooLarge {
            len: raw.len(),
            max: limits.max_bytes,
        });
    }
    let text = std::str::from_utf8(raw).map_err(|_| ContractError::InvalidUtf8)?;
    check_structure(text, limits.max_depth)?;

    let mut de = serde_json::Deserializer::from_str(text);
    let response = Response::deserialize(&mut de).map_err(|e| ContractError::Malformed {
        line: e.line(),
        column: e.column(),
        reason: safe_reason(&e),
    })?;
    de.end().map_err(|_| ContractError::TrailingContent)?;

    check_semantics(&response, registry, limits)?;
    Ok(response)
}

fn check_semantics(
    response: &Response,
    registry: &TraceRegistry,
    limits: Limits,
) -> Result<(), ContractError> {
    if response.protocol != PROTOCOL {
        return Err(ContractError::WrongProtocol);
    }
    if response.direction != "response" {
        return Err(ContractError::WrongDirection);
    }
    if response.call_id != registry.call_id() {
        return Err(ContractError::CallIdMismatch);
    }
    for reference in response
        .tool_trace_refs
        .iter()
        .chain(response.related_refs.iter())
    {
        validate_ref(reference)?;
    }

    if let Some(result) = &response.result {
        if result.len() > limits.max_result_bytes {
            return Err(ContractError::ResultTooLong {
                len: result.len(),
                max: limits.max_result_bytes,
            });
        }
    }

    match response.execution_status {
        ExecutionStatus::Completed => {
            if response.block_reason.is_some() {
                return Err(ContractError::CompletedWithBlockReason);
            }
            match &response.result {
                Some(r) if !r.trim().is_empty() => {}
                _ => return Err(ContractError::CompletedWithoutResult),
            }
            if response.tool_trace_refs.is_empty() {
                return Err(ContractError::CompletedWithoutTrace);
            }
            for trace_ref in &response.tool_trace_refs {
                match registry.traces.get(trace_ref) {
                    None => return Err(ContractError::UnknownTraceRef),
                    Some(TraceOutcome::Failed) => return Err(ContractError::FailedTraceRef),
                    Some(TraceOutcome::Ok) => {}
                }
            }
        }
        ExecutionStatus::Blocked => {
            let reason = response
                .block_reason
                .ok_or(ContractError::BlockedWithoutReason)?;
            if response.result.is_some() {
                return Err(ContractError::BlockedWithResult);
            }
            if !response.tool_trace_refs.is_empty() {
                return Err(ContractError::BlockedWithTraces);
            }
            if reason == BlockReason::SuspectedPromptInjection && response.related_refs.is_empty() {
                return Err(ContractError::InjectionWithoutRef);
            }
        }
    }

    if response.content_status == ContentStatus::ConflictingEvidence {
        let distinct: HashSet<&String> = response.related_refs.iter().collect();
        if distinct.len() < 2 {
            return Err(ContractError::ConflictWithoutEvidence);
        }
    }
    Ok(())
}

/// Reference format: starts with an ASCII alphanumeric, then alphanumerics
/// or `. _ : -`, at most 128 bytes.
pub fn validate_ref(reference: &str) -> Result<(), ContractError> {
    let mut chars = reference.chars();
    let starts_ok = matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric());
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'));
    if starts_ok && rest_ok && reference.len() <= 128 {
        Ok(())
    } else {
        Err(ContractError::InvalidRef)
    }
}

/// Scans the raw text before parsing. Enforces nesting depth and rejects
/// duplicate keys and escaped keys. Strings are skipped, so braces inside
/// values are ignored.
fn check_structure(text: &str, max_depth: usize) -> Result<(), ContractError> {
    let bytes = text.as_bytes();
    // Some(keys) marks an object, None marks an array.
    let mut stack: Vec<Option<HashSet<&str>>> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                stack.push(Some(HashSet::new()));
                check_depth(stack.len(), max_depth)?;
            }
            b'[' => {
                stack.push(None);
                check_depth(stack.len(), max_depth)?;
            }
            b'}' | b']' => {
                stack.pop();
            }
            b'"' => {
                let (content, end) = read_string(text, i)?;
                let is_key = next_non_ws(bytes, end) == Some(b':');
                if is_key {
                    if content.contains('\\') {
                        return Err(ContractError::EscapedKey);
                    }
                    if let Some(Some(keys)) = stack.last_mut() {
                        if !keys.insert(content) {
                            return Err(ContractError::DuplicateKey);
                        }
                    }
                }
                i = end;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    Ok(())
}

fn check_depth(depth: usize, max: usize) -> Result<(), ContractError> {
    if depth > max {
        Err(ContractError::TooDeep { depth, max })
    } else {
        Ok(())
    }
}

/// Returns the raw content between quotes starting at `start`, and the index
/// after the closing quote. Escapes are skipped but not decoded.
fn read_string(text: &str, start: usize) -> Result<(&str, usize), ContractError> {
    let bytes = text.as_bytes();
    let mut j = start + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'"' => return Ok((&text[start + 1..j], j + 1)),
            _ => j += 1,
        }
    }
    Err(ContractError::Malformed {
        line: 0,
        column: start,
        reason: "unterminated string".into(),
    })
}

/// Field names defined by JFP-IPC/0.2. Only these may appear in an error.
const FRAME_FIELDS: &[&str] = &[
    "protocol",
    "direction",
    "call_id",
    "execution_status",
    "content_status",
    "result",
    "block_reason",
    "tool_trace_refs",
    "related_refs",
];

/// Turns a serde error into a reason that is safe to print. serde quotes
/// unknown field names, unknown enum values and wrong-typed values from the
/// input, which could carry injected text, so those parts are dropped.
fn safe_reason(error: &serde_json::Error) -> String {
    use serde_json::error::Category;
    match error.classify() {
        Category::Eof => return "unexpected end of input".into(),
        Category::Syntax => return "invalid JSON syntax".into(),
        Category::Io => return "read error".into(),
        Category::Data => {}
    }
    let message = error.to_string();
    if let Some(rest) = message.strip_prefix("missing field `") {
        let field = rest.split('`').next().unwrap_or("");
        return match FRAME_FIELDS.iter().find(|f| **f == field) {
            Some(f) => format!("missing required field `{f}`"),
            None => "missing required field".into(),
        };
    }
    if message.starts_with("unknown field") {
        return "unknown field (not part of JFP-IPC/0.2)".into();
    }
    if message.starts_with("unknown variant") {
        return "invalid value for an enum field (check execution_status, \
                content_status and block_reason)"
            .into();
    }
    if message.starts_with("invalid type") {
        return "a field has the wrong JSON type".into();
    }
    "frame does not match JFP-IPC/0.2".into()
}

fn next_non_ws(bytes: &[u8], from: usize) -> Option<u8> {
    bytes[from..]
        .iter()
        .copied()
        .find(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
}
