//! Isolated quarantine store with a security audit ledger.
//!
//! Raw untrusted bytes go into the blob store. The audit ledger receives only
//! metadata: event ID, call ID, payload reference, SHA-256, signal source
//! and decision. The raw payload never appears in the ledger.
//!
//! The store is in-memory and scoped to one process. Persistence and
//! hash-chaining of the ledger are not implemented in this version.

use std::collections::HashMap;

use serde::Serialize;
use sha2::{Digest, Sha256};

/// Who raised the signal that led to quarantine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalSource {
    EngineDetector,
    ModelReport,
}

/// Policy decision recorded for a quarantined payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Quarantined,
}

/// One entry in the security audit ledger. Contains no payload bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuditRecord {
    pub event_id: u64,
    pub call_id: String,
    pub payload_ref: String,
    pub sha256: String,
    pub signal_source: SignalSource,
    pub decision: Decision,
}

/// Quarantine store and audit ledger.
#[derive(Debug, Default)]
pub struct QuarantineStore {
    blobs: HashMap<String, Vec<u8>>,
    audit: Vec<AuditRecord>,
}

impl QuarantineStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores `raw` in isolation and appends a metadata-only audit record.
    pub fn quarantine(
        &mut self,
        call_id: &str,
        raw: &[u8],
        signal_source: SignalSource,
    ) -> AuditRecord {
        let sha256 = to_hex(&Sha256::digest(raw));
        // 16 hex characters (64 bits) identify the payload inside one store.
        let payload_ref = format!("q-{}", &sha256[..16]);
        let event_id = self.audit.len() as u64 + 1;

        self.blobs.insert(payload_ref.clone(), raw.to_vec());

        let record = AuditRecord {
            event_id,
            call_id: call_id.to_owned(),
            payload_ref,
            sha256,
            signal_source,
            decision: Decision::Quarantined,
        };
        self.audit.push(record.clone());
        record
    }

    /// Returns the append-only audit ledger.
    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }

    /// Returns the isolated payload for `payload_ref`, if present.
    pub fn payload(&self, payload_ref: &str) -> Option<&[u8]> {
        self.blobs.get(payload_ref).map(Vec::as_slice)
    }
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
