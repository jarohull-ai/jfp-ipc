//! # jfp-ipc
//!
//! Deterministic IPC and trust boundary for untrusted LLM output.
//!
//! The LLM is an untrusted proposal generator. The engine owns tool
//! execution, permissions, call and trace registries, quarantine storage,
//! and the audit ledger. JSON Schema checks structure. The engine checks
//! provenance, isolation, and policy.
//!
//! Wire protocol: `JFP-IPC/0.2`.

pub mod detector;
pub mod error;
pub mod quarantine;
pub mod types;
pub mod validator;

pub use detector::{Detector, KeywordDetector, NoDetector};
pub use error::ContractError;
pub use quarantine::{
    verify_chain, AuditRecord, ChainError, Decision, QuarantineStore, SignalSource, GENESIS_HASH,
};
pub use types::{BlockReason, ContentStatus, ExecutionStatus, Response, PROTOCOL};
pub use validator::{
    process_frame, process_frame_with, strip_code_fence, validate_frame, Limits, TraceOutcome,
    TraceRegistry, Verdict,
};
