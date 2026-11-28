//! Wire types for JFP-IPC/0.2. Each type maps to the JSON Schema in
//! `schemas/jfp-ipc-0.2.schema.json`. Unknown fields are rejected.

use serde::{Deserialize, Serialize};

/// The only protocol identifier this crate accepts.
pub const PROTOCOL: &str = "JFP-IPC/0.2";

/// Execution status: did the engine run the requested work?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Completed,
    Blocked,
}

/// Content status: what does the evidence say about the answer?
/// This is kept separate from structure and execution. There is no
/// single confidence score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentStatus {
    Supported,
    Unverified,
    ConflictingEvidence,
}

/// Why a response was blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason {
    PermissionDenied,
    ToolUnavailable,
    SuspectedPromptInjection,
}

/// A `response` frame returned by the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub protocol: String,
    pub direction: String,
    pub call_id: String,
    pub execution_status: ExecutionStatus,
    pub content_status: ContentStatus,
    /// The model's answer. Required when completed, forbidden when blocked,
    /// so a blocked frame cannot carry injected text forward.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_reason: Option<BlockReason>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_trace_refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related_refs: Vec<String>,
}
