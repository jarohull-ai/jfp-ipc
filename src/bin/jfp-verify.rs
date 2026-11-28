//! `jfp-verify`: checks one raw model response against the JFP-IPC/0.1 contract.
//!
//! Usage:
//!   ollama run llama3 "..." | jfp-verify --call-id call-001 --traces traces.json
//!
//! The trace file maps trace references to outcomes:
//!   {"tr-1": "ok", "tr-2": "failed"}
//!
//! Exit codes:
//!   0  accepted (the verified response is printed to stdout)
//!   1  contract error, bad arguments, or I/O failure (details on stderr)
//!   2  quarantined suspected prompt injection (audit record on stderr)
//!
//! The raw frame is never printed.

use std::io::{self, Read};
use std::process::ExitCode;

use jfp_ipc::{process_frame, Limits, QuarantineStore, TraceRegistry, Verdict};

const USAGE: &str = "usage: jfp-verify --call-id <ID> --traces <FILE> [--max-bytes <N>]
  reads one JFP-IPC/0.1 response frame from stdin
  exit codes: 0 accepted, 1 contract error, 2 quarantined";

struct Args {
    call_id: String,
    traces: String,
    max_bytes: usize,
}

fn parse_args<I: Iterator<Item = String>>(mut args: I) -> Result<Args, String> {
    let mut call_id = None;
    let mut traces = None;
    let mut max_bytes = Limits::default().max_bytes;

    while let Some(flag) = args.next() {
        let value = args
            .next()
            .ok_or_else(|| format!("missing value for {flag}"))?;
        match flag.as_str() {
            "--call-id" => call_id = Some(value),
            "--traces" => traces = Some(value),
            "--max-bytes" => {
                max_bytes = value
                    .parse()
                    .map_err(|_| "--max-bytes must be a positive integer".to_string())?;
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }

    Ok(Args {
        call_id: call_id.ok_or("missing --call-id")?,
        traces: traces.ok_or("missing --traces")?,
        max_bytes,
    })
}

fn run() -> Result<ExitCode, String> {
    let args = parse_args(std::env::args().skip(1)).map_err(|e| format!("{e}\n{USAGE}"))?;
    let limits = Limits {
        max_bytes: args.max_bytes,
        ..Limits::default()
    };

    let traces_json = std::fs::read_to_string(&args.traces)
        .map_err(|e| format!("cannot read trace registry: {e}"))?;
    let registry =
        TraceRegistry::from_json(&args.call_id, &traces_json).map_err(|e| format!("{e}"))?;

    // Read one byte past the limit so an oversized frame is detected
    // without buffering unbounded input.
    let mut raw = Vec::new();
    io::stdin()
        .lock()
        .take(limits.max_bytes as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("cannot read stdin: {e}"))?;

    let mut store = QuarantineStore::new();
    match process_frame(&raw, &registry, limits, &mut store) {
        Ok(Verdict::Accepted(response)) => {
            let json = serde_json::to_string(&response)
                .map_err(|e| format!("cannot serialise verdict: {e}"))?;
            println!("{json}");
            Ok(ExitCode::SUCCESS)
        }
        Ok(Verdict::Quarantined(record)) => {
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

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("jfp-verify: {message}");
            ExitCode::from(1)
        }
    }
}
