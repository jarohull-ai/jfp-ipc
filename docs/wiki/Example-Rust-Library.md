# Example: Rust Library with a Custom Detector

**Situation.** You are building an agent or orchestrator in Rust. You want
the checks inside your process, not as a separate binary, and you want to
add injection phrases that matter in your own domain.

**Code:** [`examples/custom_detector.rs`](https://github.com/jarohull-ai/jfp-ipc/blob/main/examples/custom_detector.rs).
CI compiles it on every change, so it stays in step with the library.

```sh
cargo run --example custom_detector
```

## Adding the dependency

`jfp-ipc` is not on crates.io yet. Use the Git repository:

```toml
[dependencies]
jfp-ipc = { git = "https://github.com/jarohull-ai/jfp-ipc", tag = "v0.2.1" }
```

Pinning the tag keeps your build stable while the protocol is pre-1.0.

## The code

```rust
use std::collections::HashMap;

use jfp_ipc::{
    process_frame_with, ContractError, Detector, KeywordDetector, Limits, QuarantineStore,
    TraceOutcome, TraceRegistry, Verdict,
};

/// Built-in phrases plus words that matter in your own domain.
struct FinanceDetector {
    base: KeywordDetector,
    extra: KeywordDetector,
}

impl Detector for FinanceDetector {
    fn is_suspicious(&self, text: &str) -> bool {
        self.base.is_suspicious(text) || self.extra.is_suspicious(text)
    }
}

/// What your agent does next, decided by the engine, not by the model.
enum Next {
    UseAnswer(String),
    AskHuman(String),
    Retry(ContractError),
}

fn check_reply(
    reply: &str,
    call_id: &str,
    traces: HashMap<String, TraceOutcome>,
    store: &mut QuarantineStore,
    detector: &dyn Detector,
) -> Next {
    let registry = TraceRegistry::new(call_id, traces);
    match process_frame_with(
        reply.as_bytes(),
        &registry,
        Limits::default(),
        store,
        detector,
    ) {
        Ok(Verdict::Accepted(response)) => match response.result {
            Some(text) => Next::UseAnswer(text),
            // Blocked frames carry no result: hand the case to a person.
            None => Next::AskHuman(format!("model blocked: {:?}", response.block_reason)),
        },
        Ok(Verdict::Quarantined(record)) => {
            Next::AskHuman(format!("quarantined as {}", record.payload_ref))
        }
        Err(error) => Next::Retry(error),
    }
}
```

Setting up the detector:

```rust
let detector = FinanceDetector {
    base: KeywordDetector::default(),
    extra: KeywordDetector::with_phrases(["change the bank details", "new account number"]),
};
let mut store = QuarantineStore::new();
```

## Output

Three replies: a clean one, one asking to change bank details, and one
citing a trace that does not exist.

```
use: Paid on 14 Nov.
ask a human: quarantined as q-976dd007d28498ad
retry the model: tool trace reference is not registered for this call_id
audit records: 1
```

The second reply would pass the built-in detector. The domain phrase
`change the bank details` is what caught it.

## Points worth noticing

- **`Next` is decided by your code.** The model never chooses whether its
  answer is used.
- **Accepted does not always mean answered.** A valid `blocked` frame (for
  example `permission_denied`) is accepted but has no `result`. Handle that
  case, as `check_reply` does.
- **Keep one `QuarantineStore` per process**, so audit records form one
  chain. To persist it, write `store.audit_log()` out as JSON lines and use
  `QuarantineStore::resume_after` on restart, the way `jfp-verify` does.
- **The keyword detector is a heuristic.** For anything serious, implement
  `Detector` on top of a proper classifier. The trait has one method.
