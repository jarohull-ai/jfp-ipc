# Example: Python Integration

**Situation.** Your app, bot or notebook is written in Python and already
calls a model (OpenAI, Anthropic, Ollama, anything). You want every reply
checked before your code uses it, without rewriting anything in Rust.

**Helper:** [`examples/integrations/jfp_check.py`](https://github.com/jarohull-ai/jfp-ipc/blob/main/examples/integrations/jfp_check.py)

Needs Python 3.10 or later and `jfp-verify` on your `PATH`. No Python
packages beyond the standard library.

## The helper

```python
"""Run a model reply through jfp-verify and get a decision back."""
import json
import subprocess
from dataclasses import dataclass


@dataclass
class Verdict:
    decision: str            # "accepted", "rejected" or "quarantined"
    response: dict | None    # the verified frame, only when accepted
    detail: str              # error message or audit record


def verify(reply: str, call_id: str, traces_path: str,
           audit_log: str | None = None) -> Verdict:
    cmd = ["jfp-verify", "--call-id", call_id, "--traces", traces_path,
           "--allow-fence"]
    if audit_log:
        cmd += ["--audit-log", audit_log]
    proc = subprocess.run(cmd, input=reply, capture_output=True,
                          text=True, timeout=10)
    if proc.returncode == 0:
        return Verdict("accepted", json.loads(proc.stdout), "")
    if proc.returncode == 2:
        return Verdict("quarantined", None, proc.stderr.strip())
    return Verdict("rejected", None, proc.stderr.strip())
```

## Using it

```python
import json
import uuid
from jfp_check import verify

call_id = f"call-{uuid.uuid4().hex[:12]}"

# Your code ran the tools. Record what worked.
with open("traces.json", "w") as f:
    json.dump({"tr-1": "ok", "tr-2": "ok"}, f)

reply = ask_your_model(call_id, documents)   # your existing model call

v = verify(reply, call_id, "traces.json", audit_log="audit.jsonl")
if v.decision == "accepted":
    answer = v.response["result"]
    sources = v.response["tool_trace_refs"]
elif v.decision == "quarantined":
    alert_reviewer(v.detail)      # audit record, safe to log
else:
    retry_or_escalate(v.detail)   # the reason, safe to log
```

`ask_your_model`, `alert_reviewer` and `retry_or_escalate` stand for your
own code.

## What the helper returns

Tested against the bundled example frames:

| Input | `decision` | Notes |
|---|---|---|
| `examples/a_completed.json` | `accepted` | `response["result"]` holds the answer |
| `examples/e_injection_unreported.json` | `quarantined` | `detail` holds the audit record |
| `examples/x_forged_trace.json` | `rejected` | `detail`: trace reference is not registered |
| `examples/f_fenced.md` | `accepted` | the ```` ```json ```` block is unwrapped |
| `Sure! Here you go` | `rejected` | `detail`: invalid JSON syntax |

## Points worth noticing

- **`detail` is safe to log.** `jfp-verify` never puts text from the frame
  into its messages, so logging `detail` cannot leak an injected payload
  into your logs or dashboards.
- **Do not fall back to the raw reply** when the decision is not
  `accepted`. That would undo the whole check.
- **Use one call ID per model call**, as above. It stops a reply meant for
  one question being reused for another.
