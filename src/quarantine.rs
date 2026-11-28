//! Quarantine store and tamper-evident audit ledger.
//!
//! Raw untrusted bytes go into the blob store. The audit ledger receives only
//! metadata: event ID, time, call ID, payload reference, SHA-256 of the
//! payload, signal source and decision. The raw payload never appears in the
//! ledger.
//!
//! Each audit record carries `prev_hash`, the `entry_hash` of the record
//! before it. [`verify_chain`] recomputes every hash, so editing, deleting or
//! reordering a record is detected. A chain proves the log was not altered
//! after writing. It does not prove the log was complete when written, and
//! anyone with write access can rebuild a new valid chain from scratch.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// `prev_hash` of the first record in a ledger.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Who raised the signal that led to quarantine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalSource {
    EngineDetector,
    ModelReport,
}

impl SignalSource {
    fn as_str(self) -> &'static str {
        match self {
            Self::EngineDetector => "engine_detector",
            Self::ModelReport => "model_report",
        }
    }
}

/// Policy decision recorded for a quarantined payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Quarantined,
}

impl Decision {
    fn as_str(self) -> &'static str {
        match self {
            Self::Quarantined => "quarantined",
        }
    }
}

/// One entry in the security audit ledger. Contains no payload bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditRecord {
    pub event_id: u64,
    pub unix_time: u64,
    pub call_id: String,
    pub payload_ref: String,
    pub sha256: String,
    pub signal_source: SignalSource,
    pub decision: Decision,
    pub prev_hash: String,
    pub entry_hash: String,
}

impl AuditRecord {
    /// Hash over every field except `entry_hash`. Each field is length-
    /// prefixed, so no field value can shift bytes into its neighbour.
    pub fn compute_hash(&self) -> String {
        let mut h = Sha256::new();
        let event_id = self.event_id.to_string();
        let unix_time = self.unix_time.to_string();
        for field in [
            event_id.as_str(),
            unix_time.as_str(),
            self.call_id.as_str(),
            self.payload_ref.as_str(),
            self.sha256.as_str(),
            self.signal_source.as_str(),
            self.decision.as_str(),
            self.prev_hash.as_str(),
        ] {
            h.update((field.len() as u64).to_be_bytes());
            h.update(field.as_bytes());
        }
        to_hex(&h.finalize())
    }
}

/// Why a ledger failed verification. `event_id` names the first bad record.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChainError {
    #[error("record {event_id}: event_id is out of sequence")]
    Sequence { event_id: u64 },
    #[error("record {event_id}: prev_hash does not match the previous record")]
    BrokenLink { event_id: u64 },
    #[error("record {event_id}: entry_hash does not match its contents")]
    Tampered { event_id: u64 },
}

/// Verifies a complete ledger from its first record.
pub fn verify_chain(records: &[AuditRecord]) -> Result<(), ChainError> {
    let mut prev = GENESIS_HASH.to_owned();
    for (i, record) in records.iter().enumerate() {
        let event_id = record.event_id;
        if event_id != i as u64 + 1 {
            return Err(ChainError::Sequence { event_id });
        }
        if record.prev_hash != prev {
            return Err(ChainError::BrokenLink { event_id });
        }
        if record.entry_hash != record.compute_hash() {
            return Err(ChainError::Tampered { event_id });
        }
        prev.clone_from(&record.entry_hash);
    }
    Ok(())
}

/// Quarantine store and audit ledger.
#[derive(Debug)]
pub struct QuarantineStore {
    blobs: HashMap<String, Vec<u8>>,
    audit: Vec<AuditRecord>,
    next_event_id: u64,
    last_hash: String,
}

impl Default for QuarantineStore {
    fn default() -> Self {
        Self::new()
    }
}

impl QuarantineStore {
    /// Creates an empty store that starts a new ledger.
    pub fn new() -> Self {
        Self {
            blobs: HashMap::new(),
            audit: Vec::new(),
            next_event_id: 1,
            last_hash: GENESIS_HASH.to_owned(),
        }
    }

    /// Creates a store that continues an existing ledger after `last`.
    /// Verify the existing ledger with [`verify_chain`] first.
    pub fn resume_after(last: &AuditRecord) -> Self {
        Self {
            blobs: HashMap::new(),
            audit: Vec::new(),
            next_event_id: last.event_id + 1,
            last_hash: last.entry_hash.clone(),
        }
    }

    /// Stores `raw` in isolation and appends a metadata-only audit record.
    pub fn quarantine(
        &mut self,
        call_id: &str,
        raw: &[u8],
        signal_source: SignalSource,
    ) -> AuditRecord {
        let sha256 = to_hex(&Sha256::digest(raw));
        // 16 hex characters (64 bits) identify the payload in one store.
        let payload_ref = format!("q-{}", &sha256[..16]);
        let unix_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        self.blobs.insert(payload_ref.clone(), raw.to_vec());

        let mut record = AuditRecord {
            event_id: self.next_event_id,
            unix_time,
            call_id: call_id.to_owned(),
            payload_ref,
            sha256,
            signal_source,
            decision: Decision::Quarantined,
            prev_hash: self.last_hash.clone(),
            entry_hash: String::new(),
        };
        record.entry_hash = record.compute_hash();

        self.next_event_id += 1;
        self.last_hash.clone_from(&record.entry_hash);
        self.audit.push(record.clone());
        record
    }

    /// Records appended by this store, oldest first.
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
