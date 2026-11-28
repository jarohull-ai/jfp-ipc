# jfp-ipc wiki

`jfp-ipc` checks what a language model says before your program acts on it.

The model must answer in one small JSON frame. `jfp-verify` (or the Rust
library) reads that frame and makes one of three decisions:

| Exit code | Decision | What your program should do |
|---|---|---|
| `0` | accepted | use the answer |
| `1` | rejected | do not use it; retry, or hand it to a person |
| `2` | quarantined | do not use it; a possible prompt injection was stored for review |

## Start here

- [Getting Started](Getting-Started): download, first run, five minutes
- [How It Works](How-It-Works): the frame, the trace registry, the three decisions

## Examples of use

Each example was run before it was written up. The code is also in the
repository, so you can run it yourself.

| Example | Who it is for |
|---|---|
| [Shell script gate](Example-Shell-Script-Gate) | anyone running a local model with Ollama |
| [Python integration](Example-Python-Integration) | Python apps, bots and notebooks |
| [Rust library with a custom detector](Example-Rust-Library) | Rust agents and orchestrators |
| [Prompt regression tests in CI](Example-CI-Prompt-Regression) | teams changing prompts or switching models |
| [Reviewing the audit log and quarantine](Example-Audit-Review) | whoever checks what was blocked and why |

## Reference

- [Injection Test Results](Injection-Test-Results): 13 attacks and 5 harmless emails on five small models
- [Error Messages](Error-Messages): every rejection reason and what usually causes it
- [Limits](Limits): what `jfp-ipc` does not protect against

## Status

Early prototype, version 0.2.1, protocol `JFP-IPC/0.2`. The protocol may
change before 1.0.
