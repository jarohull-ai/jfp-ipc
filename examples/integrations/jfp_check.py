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
