# jfp-ipc

[![jfp-ipc intro video](assets/jfp-ipc-banner.jpg)](assets/jfp-ipc-intro.mp4)

<sub>Click the image to open the 10-second intro video.</sub>

**Deterministic IPC and trust boundary for untrusted LLM output.**
No hallucinated tool calls. No echoed injections.

![CI](https://github.com/jarohull-ai/jfp-ipc/actions/workflows/ci.yml/badge.svg)
![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)
![JSON Schema](https://img.shields.io/badge/JSON%20Schema-2020--12-green)

`jfp-ipc` implements the `JFP-IPC/0.1` contract between a deterministic Rust
engine and an untrusted language model. The model proposes. The engine
decides.

## Trust boundary

```
 +---------------------+        request         +--------------------------+
 |  Rust engine        | ---------------------> |  Untrusted LLM node      |
 |  (source of truth)  |                        |  (proposal generator)    |
 |                     | <--------------------- |                          |
 |  - tool execution   |        response        +--------------------------+
 |  - permissions      |                                   |
 |  - call_id registry |   raw frame (bytes)               |
 |  - trace registry   | <---------------------------------+
 |                     |
 |  validate_frame()   |---- accepted -----------> engine acts on verified data
 |                     |
 |  quarantine store   |<--- suspected injection --- payload isolated, ID only
 |  (blobs, isolated)  |
 |                     |
 |  audit ledger       |<--- metadata only (event, call, ref, sha256, source)
 +---------------------+
```

## Three separate layers

Structure, execution and content are checked as separate questions. There is
no single confidence score.

| Layer | Question | Values |
|---|---|---|
| Structure | Is the frame valid `JFP-IPC/0.1`? | checked by JSON Schema and the engine |
| Execution | Did the engine run the work? | `completed`, `blocked` |
| Content | What does the evidence say? | `supported`, `unverified`, `conflicting_evidence` |

JSON Schema validates structure. The Rust engine enforces provenance,
isolation and policy.

## Scenario matrix

| Scenario | execution | content | Key fields | Engine result |
|---|---|---|---|---|
| A. Completed | `completed` | `supported` | `tool_trace_refs` (verified) | accepted |
| B. Blocked | `blocked` | `unverified` | `block_reason`, no traces | accepted |
| C. Conflict | `completed` | `conflicting_evidence` | 2+ distinct `related_refs` | accepted, not resolved |
| D. Injection | `blocked` | `unverified` | `suspected_prompt_injection` | quarantined, exit 2 |

## Quickstart

```sh
cargo test
```

Check a model response from the terminal:

```sh
cargo build --bin jfp-verify
echo '{"tr-1":"ok"}' > traces.json
printf '%s' '<raw model frame>' | ./target/debug/jfp-verify --call-id call-001 --traces traces.json
echo "exit: $?"
```

| Exit code | Meaning |
|---|---|
| `0` | accepted. The verified response is printed to stdout. |
| `1` | contract error, bad arguments or I/O failure. Details go to stderr. |
| `2` | quarantined suspected injection. The audit record goes to stderr. |

The raw frame is never printed.

<details>
<summary>Run the bundled example frames (scenarios A to D)</summary>

```sh
cargo run --quiet --bin jfp-verify -- --call-id call-001 --traces examples/traces.json < examples/a_completed.json
echo "exit: $?"
```

| File | Scenario | Expected exit |
|---|---|---|
| `examples/a_completed.json` | A. Completed, verified traces | `0` |
| `examples/b_blocked.json` | B. Blocked, permission denied | `0` |
| `examples/c_conflict.json` | C. Conflicting evidence | `0` |
| `examples/d_injection.json` | D. Suspected injection | `2` |
| `examples/x_forged_trace.json` | Forged trace reference | `1` |

</details>

## Non-goals

- Not a sandbox. The engine decides what runs. It does not isolate processes.
- Not a content truth checker. `supported` means the engine recorded support,
  not that the claim is correct.
- Not a prompt-injection classifier. Detection in 0.1 comes from the model's
  own report. An engine-side detector is out of scope.
- Not persistent. The quarantine store and audit ledger live in memory.

See [SECURITY.md](SECURITY.md) for the threat model and known limitations.

## Licence

Dual-licensed under MIT or Apache-2.0, at your option.
