# Error Messages

Every rejection (exit 1) prints one line to stderr:

```
jfp-verify: contract violation: <reason>
```

Errors are reported one at a time. Fix the first and run again.

Messages never quote text from the model's reply, because that text may
carry an injection. Field names in messages are always the protocol's own.

## Format problems

| Message | Usual cause | Fix |
|---|---|---|
| `malformed frame ... invalid JSON syntax` | prose before the JSON, such as `Sure! Here it is:` | tighten the prompt; the model must reply with JSON only |
| `output is not a single fenced JSON block` | text after a ```` ``` ```` block, or two blocks | same as above |
| `trailing content after JSON document` | text after the closing `}` | same as above |
| `malformed frame ... unterminated string` or `... unexpected end of input` | the reply was cut off | raise the model's output token limit. (In 0.2.1 the first form reports `line 0`; the column is still correct.) |
| `malformed frame ... missing required field `content_status`` | the model left out a field | the field is named; add it to the prompt's examples |
| `malformed frame ... unknown field (not part of JFP-IPC/0.2)` | the model added its own field | the prompt's examples should show only allowed fields |
| `malformed frame ... invalid value for an enum field` | a status spelled wrong, e.g. `"done"` | list the allowed values in the prompt |
| `malformed frame ... a field has the wrong JSON type` | e.g. `"tool_trace_refs": "tr-1"` instead of a list | show a list in the prompt's examples |
| `duplicate key in JSON object` | the same field twice | usually a confused model; retry |
| `object key contains escape sequences` | a key written like `"call_id"` | not normal model output; treat as suspicious |
| `frame is not valid UTF-8` | binary or broken encoding | check how you capture the model's output |
| `frame is N bytes, limit is M` | reply too long | raise `--max-bytes` or ask for shorter answers |
| `JSON nesting depth N exceeds limit M` | deeply nested JSON | not normal model output; treat as suspicious |

## Protocol problems

| Message | Usual cause | Fix |
|---|---|---|
| `unsupported protocol identifier` | wrong `protocol`, e.g. `JFP-IPC/0.1` | the prompt must say `JFP-IPC/0.2` |
| `direction must be 'response'` | the model wrote `request` | check the prompt |
| `call_id does not match the active invocation` | wrong call ID, or a reply reused from another call | fill `<CALL_ID>` in the prompt, and pass the same value to `--call-id` |
| `reference does not match the allowed format` | a trace ID with spaces, slashes or similar | use IDs like `tr-1` |

## Evidence problems

| Message | Usual cause | Fix |
|---|---|---|
| `tool trace reference is not registered for this call_id` | the model cited a source that does not exist | this is the check working; retry, or check the trace list in the prompt matches `traces.json` |
| `tool trace reference points to a failed trace` | the model used a tool result your code marked `failed` | this is the check working |
| `completed response must cite at least one tool trace` | answer with no sources | the prompt requires `tool_trace_refs` for completed replies |
| `conflicting_evidence requires at least two distinct related_refs` | conflict claimed with one source | the prompt's conflict example shows two |

## Status problems

| Message | Usual cause |
|---|---|
| `completed response must carry a non-empty result` | answered but left `result` empty or out |
| `completed response must not carry a block_reason` | mixed up completed and blocked |
| `blocked response must carry a block_reason` | refused without saying why |
| `blocked response must not carry a result` | refused but still answered. Seen in practice: a model added a made-up date here |
| `blocked response must not cite tool traces` | used `tool_trace_refs` instead of `related_refs` on a refusal |
| `suspected prompt injection must reference the payload in related_refs` | flagged an injection without saying where |
| `result is N bytes, limit is M` | answer over 32 KiB |

## Problems with your own setup

These end in exit 1 too, before any frame is checked.

| Message | Cause |
|---|---|
| `cannot read trace registry: ...` | the `--traces` file does not exist |
| `trace registry is invalid: ...` | the file is not `{"id": "ok" or "failed", ...}`, or `--call-id` has an invalid format |
| `audit log is broken: ...` | the audit log was edited; see [Audit Review](Example-Audit-Review) |
| `missing --call-id`, `unknown flag ...` | wrong command line; run `jfp-verify` alone for usage |
