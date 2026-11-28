# Security Policy

## Threat model

The LLM is untrusted. Its output may be wrong, forged, oversized, or carry
a prompt injection that arrived through the documents or tool results it
read. The engine treats every model frame as data and never as instructions.

| Threat | Control |
|---|---|
| Frame too large (memory exhaustion) | `Limits::max_bytes`, stdin read capped at one byte past the limit |
| Deeply nested JSON (stack exhaustion) | `Limits::max_depth`, checked before parsing |
| Oversized answer | `Limits::max_result_bytes` |
| Duplicate keys (last-write-wins smuggling) | pre-parse scanner rejects duplicates |
| Escaped keys (duplicate bypass via `c`) | rejected outright |
| Prose around the JSON | trailing content rejected; `--allow-fence` accepts only one clean fence |
| Unknown fields | `#[serde(deny_unknown_fields)]` |
| Invented tool results | every `tool_trace_refs` entry must exist in the registry and have succeeded |
| Replayed or cross-call frames | `call_id` must match the active call |
| Model claiming engine-only roles | only `direction: response` is accepted |
| Injected text carried in a blocked frame | blocked frames must not carry `result` |
| Injection the model reports | quarantined with `signal_source: model_report` |
| Injection the model does not report | engine detector scans `result`, quarantined with `signal_source: engine_detector` |
| Echo of injected payloads | quarantined frames are never printed; the audit log holds metadata and SHA-256 only |
| Edited or deleted audit records | SHA-256 hash chain, `--verify-audit`, refusal to append to a broken log |

## What the JSON Schema does not check

The schema checks structure and the status rules. Provenance, registry
membership, duplicate and escaped keys, size limits and injection detection
are enforced in Rust only. Do not rely on the schema alone.

## Known limitations

- The keyword detector catches common, unobfuscated phrases only. It misses
  paraphrases, other languages, encodings and split payloads. Use
  `process_frame_with` with a stronger detector where it matters.
- A cited trace proves the tool ran and succeeded. It does not prove the
  `result` text is supported by that trace's output.
- The hash chain detects edits, deletions and reordering. It does not stop
  someone with write access from replacing the whole log with a new valid
  chain. Keep the log out of reach of the process that runs the model, or
  copy the latest `entry_hash` somewhere else.
- Concurrent writers to one audit log are not coordinated.
- Malformed frames are rejected (exit 1) and not stored in quarantine.
- Reference length is capped at 128 bytes. This is a design choice.

## Reporting a vulnerability

Do not open a public issue for a suspected bypass. Contact the maintainer
privately through the contact address on the maintainer's GitHub profile.
