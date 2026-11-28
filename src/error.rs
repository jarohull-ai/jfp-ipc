//! Typed errors for the JFP-IPC/0.1 trust boundary.
//!
//! Error messages never contain bytes from the untrusted frame. Only
//! positions and fixed descriptions are reported.

use thiserror::Error;

/// Every reason the engine rejects a frame. Any of these means the frame is
/// not accepted, and the caller must not act on its contents.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ContractError {
    /// The frame exceeds the configured byte limit.
    #[error("frame is {len} bytes, limit is {max}")]
    TooLarge { len: usize, max: usize },
    /// The JSON nests deeper than the configured limit.
    #[error("JSON nesting depth {depth} exceeds limit {max}")]
    TooDeep { depth: usize, max: usize },
    /// An object contains the same key twice.
    #[error("duplicate key in JSON object")]
    DuplicateKey,
    /// Keys with escape sequences are rejected, so duplicate detection
    /// cannot be bypassed by writing `"a"` instead of `"a"`.
    #[error("object key contains escape sequences")]
    EscapedKey,
    /// The frame is not valid JSON or does not fit the frame type. `reason`
    /// is built only from fixed text and field names defined by the
    /// protocol, never from the frame's own bytes.
    #[error("malformed frame at line {line}, column {column}: {reason}")]
    Malformed {
        line: usize,
        column: usize,
        reason: String,
    },
    /// The frame is not valid UTF-8.
    #[error("frame is not valid UTF-8")]
    InvalidUtf8,
    /// The frame has trailing content after the single JSON document.
    #[error("trailing content after JSON document")]
    TrailingContent,
    /// The protocol identifier is not `JFP-IPC/0.1`.
    #[error("unsupported protocol identifier")]
    WrongProtocol,
    /// The model may only return `response` frames.
    #[error("direction must be 'response'")]
    WrongDirection,
    /// The frame refers to a different invocation than the active one.
    #[error("call_id does not match the active invocation")]
    CallIdMismatch,
    /// A reference does not match the allowed reference format.
    #[error("reference does not match the allowed format")]
    InvalidRef,
    /// A tool trace reference is not in the engine's registry for this call.
    #[error("tool trace reference is not registered for this call_id")]
    UnknownTraceRef,
    /// A tool trace reference points to a trace that failed.
    #[error("tool trace reference points to a failed trace")]
    FailedTraceRef,
    /// A completed response must cite at least one tool trace.
    #[error("completed response must cite at least one tool trace")]
    CompletedWithoutTrace,
    /// A completed response must carry a non-empty result.
    #[error("completed response must carry a non-empty result")]
    CompletedWithoutResult,
    /// A blocked response must not carry a result.
    #[error("blocked response must not carry a result")]
    BlockedWithResult,
    /// The result is longer than the configured limit.
    #[error("result is {len} bytes, limit is {max}")]
    ResultTooLong { len: usize, max: usize },
    /// The model output is wrapped in text or more than one code fence.
    #[error("output is not a single fenced JSON block")]
    BadFence,
    /// A completed response must not carry a block reason.
    #[error("completed response must not carry a block_reason")]
    CompletedWithBlockReason,
    /// A blocked response must say why it was blocked.
    #[error("blocked response must carry a block_reason")]
    BlockedWithoutReason,
    /// A blocked response must not cite tool traces.
    #[error("blocked response must not cite tool traces")]
    BlockedWithTraces,
    /// A suspected injection must reference the payload by ID.
    #[error("suspected prompt injection must reference the payload in related_refs")]
    InjectionWithoutRef,
    /// Conflicting evidence needs at least two distinct evidence references.
    #[error("conflicting_evidence requires at least two distinct related_refs")]
    ConflictWithoutEvidence,
    /// The trace registry file could not be loaded.
    #[error("trace registry is invalid: {0}")]
    Registry(String),
}
