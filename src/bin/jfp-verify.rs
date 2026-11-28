//! `jfp-verify`: checks one raw model response against the JFP-IPC/0.2 contract.
//!
//! Verify a frame:
//!   model-output | jfp-verify --call-id call-001 --traces traces.json \
//!       [--audit-log audit.jsonl] [--quarantine-dir quarantine/] \
//!       [--allow-fence] [--detector keyword|none] [--max-bytes N]
//!
//! Verify an audit log:
//!   jfp-verify --verify-audit audit.jsonl
//!
//! The trace file is written by whatever ran the tools, never by the model:
//!   {"tr-1": "ok", "tr-2": "failed"}
//!
//! Exit codes:
//!   0  accepted (the verified response is printed to stdout)
//!      or, with --verify-audit, the audit chain is intact
//!   1  contract error, bad arguments, I/O failure, or a broken audit chain
//!   2  quarantined suspected prompt injection (audit record on stderr)
//!
//! The raw frame and a quarantined result are never printed.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use jfp_ipc::{
    process_frame_with, strip_code_fence, verify_chain, AuditRecord, Detector, KeywordDetector,
    Limits, NoDetector, QuarantineStore, TraceRegistry, Verdict,
};

const USAGE: &str = "usage:
  jfp-verify --call-id <ID> --traces <FILE> [--audit-log <FILE>] [--quarantine-dir <DIR>]
             [--allow-fence] [--detector keyword|none] [--max-bytes <N>]
      reads one JFP-IPC/0.2 response frame from stdin
  jfp-verify --verify-audit <FILE>
      checks the hash chain of an audit log
exit codes: 0 accepted / chain intact, 1 error, 2 quarantined";

enum Mode {
    Verify(VerifyArgs),
    VerifyAudit(PathBuf),
}

struct VerifyArgs {
    call_id: String,
    traces: PathBuf,
    audit_log: Option<PathBuf>,
    quarantine_dir: Option<PathBuf>,
    allow_fence: bool,
    use_detector: bool,
    max_bytes: usize,
}

fn parse_args<I: Iterator<Item = String>>(mut args: I) -> Result<Mode, String> {
    let mut call_id = None;
    let mut traces = None;
    let mut audit_log = None;
    let mut quarantine_dir = None;
    let mut verify_audit = None;
    let mut allow_fence = false;
    let mut use_detector = true;
    let mut max_bytes = Limits::default().max_bytes;

    while let Some(flag) = args.next() {
        if flag == "--allow-fence" {
            allow_fence = true;
            continue;
        }
        let value = args
            .next()
            .ok_or_else(|| format!("missing value for {flag}"))?;
        match flag.as_str() {
            "--call-id" => call_id = Some(value),
            "--traces" => traces = Some(PathBuf::from(value)),
            "--audit-log" => audit_log = Some(PathBuf::from(value)),
            "--quarantine-dir" => quarantine_dir = Some(PathBuf::from(value)),
            "--verify-audit" => verify_audit = Some(PathBuf::from(value)),
            "--detector" => {
                use_detector = match value.as_str() {
                    "keyword" => true,
                    "none" => false,
                    _ => return Err("--detector must be 'keyword' or 'none'".into()),
                }
            }
            "--max-bytes" => {
                max_bytes = value
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("--max-bytes must be a positive integer")?;
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }

    if let Some(path) = verify_audit {
        return Ok(Mode::VerifyAudit(path));
    }
    Ok(Mode::Verify(VerifyArgs {
        call_id: call_id.ok_or("missing --call-id")?,
        traces: traces.ok_or("missing --traces")?,
        audit_log,
        quarantine_dir,
        allow_fence,
        use_detector,
        max_bytes,
    }))
}

/// Reads an audit log and checks its chain. A missing file is an empty log.
fn load_audit(path: &Path) -> Result<Vec<AuditRecord>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read audit log: {e}")),
    };
    let mut records = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let record: AuditRecord = serde_json::from_str(line)
            .map_err(|_| format!("audit log line {} is not a valid record", n + 1))?;
        records.push(record);
    }
    verify_chain(&records).map_err(|e| format!("audit log is broken: {e}"))?;
    Ok(records)
}

fn run_verify_audit(path: &Path) -> Result<ExitCode, String> {
    let records = load_audit(path)?;
    println!("audit chain intact: {} record(s)", records.len());
    Ok(ExitCode::SUCCESS)
}

fn run_verify(args: VerifyArgs) -> Result<ExitCode, String> {
    let limits = Limits {
        max_bytes: args.max_bytes,
        ..Limits::default()
    };

    let traces_json =
        fs::read_to_string(&args.traces).map_err(|e| format!("cannot read trace registry: {e}"))?;
    let registry =
        TraceRegistry::from_json(&args.call_id, &traces_json).map_err(|e| format!("{e}"))?;

    // Refuse to extend a log that has already been tampered with.
    let mut store = match &args.audit_log {
        Some(path) => match load_audit(path)?.last() {
            Some(last) => QuarantineStore::resume_after(last),
            None => QuarantineStore::new(),
        },
        None => QuarantineStore::new(),
    };

    // Read one byte past the limit so an oversized frame is detected
    // without buffering unbounded input.
    let mut input = Vec::new();
    io::stdin()
        .lock()
        .take(limits.max_bytes as u64 + 1)
        .read_to_end(&mut input)
        .map_err(|e| format!("cannot read stdin: {e}"))?;

    let frame = if args.allow_fence {
        match strip_code_fence(&input) {
            Ok(frame) => frame,
            Err(error) => {
                eprintln!("jfp-verify: contract violation: {error}");
                return Ok(ExitCode::from(1));
            }
        }
    } else {
        &input[..]
    };

    let keyword = KeywordDetector::default();
    let detector: &dyn Detector = if args.use_detector {
        &keyword
    } else {
        &NoDetector
    };

    match process_frame_with(frame, &registry, limits, &mut store, detector) {
        Ok(Verdict::Accepted(response)) => {
            let json = serde_json::to_string(&response)
                .map_err(|e| format!("cannot serialise verdict: {e}"))?;
            println!("{json}");
            Ok(ExitCode::SUCCESS)
        }
        Ok(Verdict::Quarantined(record)) => {
            persist_quarantine(&args, &store, &record)?;
            let json = serde_json::to_string(&record)
                .map_err(|e| format!("cannot serialise audit record: {e}"))?;
            eprintln!("{json}");
            Ok(ExitCode::from(2))
        }
        Err(error) => {
            eprintln!("jfp-verify: contract violation: {error}");
            Ok(ExitCode::from(1))
        }
    }
}

/// Writes the payload before the audit record, so every logged event has
/// its payload on disk. Any failure exits 1, which still rejects the frame.
fn persist_quarantine(
    args: &VerifyArgs,
    store: &QuarantineStore,
    record: &AuditRecord,
) -> Result<(), String> {
    if let Some(dir) = &args.quarantine_dir {
        let payload = store
            .payload(&record.payload_ref)
            .ok_or("quarantined payload missing from store")?;
        fs::create_dir_all(dir).map_err(|e| format!("cannot create quarantine dir: {e}"))?;
        let path = dir.join(format!("{}.bin", record.payload_ref));
        fs::write(&path, payload).map_err(|e| format!("cannot write quarantine file: {e}"))?;
    }
    if let Some(path) = &args.audit_log {
        let line = serde_json::to_string(record)
            .map_err(|e| format!("cannot serialise audit record: {e}"))?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("cannot open audit log: {e}"))?;
        writeln!(file, "{line}").map_err(|e| format!("cannot write audit log: {e}"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let result = parse_args(std::env::args().skip(1))
        .map_err(|e| format!("{e}\n{USAGE}"))
        .and_then(|mode| match mode {
            Mode::Verify(args) => run_verify(args),
            Mode::VerifyAudit(path) => run_verify_audit(&path),
        });
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("jfp-verify: {message}");
            ExitCode::from(1)
        }
    }
}
