# How It Works

## Who does what

```
 your program                               the model
 +---------------------------------+        +----------------------+
 | 1. runs the tools               |        |                      |
 |    (read a file, call an API)   |        |                      |
 | 2. writes traces.json           |        |                      |
 | 3. sends prompt + tool results  | -----> | 4. answers in one    |
 |                                 |        |    JSON frame        |
 | 5. jfp-verify checks the frame  | <----- |                      |
 | 6. acts on the exit code        |        |                      |
 +---------------------------------+        +----------------------+
```

The key rule: **your program decides what happened, the model only
reports.** Your program ran the tools, so your program writes the list of
tool results. The model can only point at entries on that list.

## The trace registry (`traces.json`)

Every time your program runs a tool, it gives the result an ID and records
whether the tool worked:

```json
{"tr-1": "ok", "tr-2": "ok", "tr-3": "failed"}
```

IDs start with a letter or digit, then letters, digits or `. _ : -`, up to
128 characters.

`jfp-verify` rejects any reply that:

- cites an ID that is not in this file (the model invented a source), or
- cites an ID marked `failed` (the model relied on a tool that did not work).

## The frame

The model answers with one JSON object, for example:

```json
{
  "protocol": "JFP-IPC/0.2",
  "direction": "response",
  "call_id": "call-001",
  "execution_status": "completed",
  "content_status": "supported",
  "result": "Invoice 42 was paid on 14 November.",
  "tool_trace_refs": ["tr-1"]
}
```

| Field | Meaning |
|---|---|
| `protocol` | always `JFP-IPC/0.2` |
| `direction` | always `response` |
| `call_id` | must match the call your program started |
| `execution_status` | `completed` (answered) or `blocked` (refused) |
| `content_status` | `supported`, `unverified` or `conflicting_evidence` |
| `result` | the answer. Required when completed, forbidden when blocked |
| `block_reason` | when blocked: `permission_denied`, `tool_unavailable` or `suspected_prompt_injection` |
| `tool_trace_refs` | when completed: the tool results the answer used |
| `related_refs` | tool results behind a block or a conflict |

Getting the model to produce this: give it the system prompt in
[`examples/model_prompt.md`](https://github.com/jarohull-ai/jfp-ipc/blob/main/examples/model_prompt.md),
with your call ID and trace IDs filled in.

## The three decisions

**Accepted (exit 0).** The frame is valid, every cited tool result exists
and worked, and the injection detector found nothing. The verified frame is
printed on stdout.

**Rejected (exit 1).** Something is wrong: broken JSON, a missing or extra
field, a made-up trace ID, a wrong call ID, text around the JSON, and so
on. The reason goes to stderr. See [Error Messages](Error-Messages).

**Quarantined (exit 2).** The frame is valid, but either the model said
"this looks like an injection" (`model_report`) or the engine's detector
found an injection phrase in the answer (`engine_detector`). The raw frame
goes to the quarantine folder, a metadata record goes to the audit log, and
nothing from the frame is printed.

Exit 1 and exit 2 mean the same thing to your program: **do not use this
output.** The difference is for the person reviewing it later.

## Options you will use most

| Flag | Use it when |
|---|---|
| `--allow-fence` | the model wraps its JSON in a ```` ```json ```` block (most models do) |
| `--audit-log audit.jsonl` | you want a permanent, tamper-evident record of quarantines |
| `--quarantine-dir quarantine/` | you want to keep the blocked frames for review |
| `--detector none` | you run your own injection detection elsewhere |
| `--verify-audit audit.jsonl` | you want to check the log was not edited |

Run `jfp-verify` with no arguments to see the full usage.
