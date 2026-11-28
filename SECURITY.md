# Security Policy

## Threat model

The LLM is untrusted. Its output may be wrong, forged, oversized, or an
attempt at prompt injection. The engine treats every model frame as data and
never as instructions.

What the engine enforces:

| Threat | Control |
|---|---|
| Frame too large (memory exhaustion) | `Limits::max_bytes`, read one byte past the limit |
| Deeply nested JSON (stack exhaustion) | `Limits::max_depth`, checked before parsing |
| Duplicate keys (last-write-wins smuggling) | Pre-parse scanner, rejects duplicates |
| Escaped keys (duplicate bypass via `c`) | Rejected outright |
| Trailing content after the JSON document | `Deserializer::end()` |
| Unknown fields | `#[serde(deny_unknown_fields)]` |
| Forged tool trace references | Checked against the engine's registry for this `call_id` |
| Replayed or cross-call frames | `call_id` must match the active invocation |
| Model claiming engine-only roles | Only `direction: response` is accepted |
| Echo of injected payloads | Payloads are referenced by ID, stored in isolation, and never printed |
| Tampered or unverified evidence | Structural, execution and content status are checked separately |

## What the JSON Schema does not check

The schema validates structure only. Provenance, registry membership,
reference format, duplicate keys, size limits and the status rules are
enforced in Rust. Do not rely on the schema alone.

## Known limitations

- The quarantine store is in-memory and scoped to one process. Persistence
  and tamper-evident chaining of the audit ledger are not implemented in
  0.1.
- Only `model_report` is a signal source. An engine-side injection detector
  is not part of this version.
- A frame that is malformed and also reports an injection is rejected with
  exit code 1, not quarantined. Malformed frames are not stored.
- The duplicate-key scanner works on raw JSON text. Keys containing escape
  sequences are rejected, so the scanner never needs to decode them.
- Reference length is capped at 128 bytes. This is a design choice, not a
  spec requirement.

## Reporting a vulnerability

Do not open a public issue for a suspected bypass. Contact the maintainer
privately through the contact address on the maintainer's GitHub profile.
