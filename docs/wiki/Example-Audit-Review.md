# Example: Reviewing the Audit Log and Quarantine

**Situation.** `jfp-verify` has been running with `--audit-log` and
`--quarantine-dir`. You, or whoever is responsible, want to see what was
blocked, confirm nobody edited the record, and look at the blocked frames
safely.

## 1. Check the log has not been edited

```sh
jfp-verify --verify-audit audit.jsonl
echo "exit: $?"
```

Intact:

```
audit chain intact: 3 record(s)
exit: 0
```

After changing `call-001` to `call-002` in the first record by hand:

```
jfp-verify: audit log is broken: record 1: entry_hash does not match its contents
exit: 1
```

`jfp-verify` also refuses to add new records to a broken log, so a tampered
log stays visibly tampered.

## 2. See what was blocked

Each line of `audit.jsonl` is one event:

```json
{"event_id":1,"unix_time":1795865608,"call_id":"call-001","payload_ref":"q-a17f4357a1466857","sha256":"a17f4357a146...","signal_source":"model_report","decision":"quarantined","prev_hash":"0000...","entry_hash":"..."}
```

| Field | Meaning |
|---|---|
| `call_id` | which call it came from |
| `signal_source` | `model_report`: the model flagged it. `engine_detector`: the model did not, the engine caught it |
| `payload_ref` | file name of the blocked frame in the quarantine folder |
| `sha256` | fingerprint of that frame |
| `prev_hash`, `entry_hash` | the chain that makes edits detectable |

A quick summary with `jq`:

```sh
jq -r '[.event_id, (.unix_time | todate), .call_id, .signal_source, .payload_ref] | @tsv' audit.jsonl
```

Output after running the two bundled injection examples
(`d_injection.json`, then `e_injection_unreported.json`):

```
1	2026-11-28T11:33:28Z	call-001	model_report	q-a17f4357a1466857
2	2026-11-28T11:33:28Z	call-001	engine_detector	q-e4a6060bf5ec35c8
```

`engine_detector` entries are the interesting ones. They mean the model was
fooled and did not notice.

## 3. Look at a blocked frame

The frames are stored as they arrived, in `quarantine/<payload_ref>.bin`.

```sh
sha256sum quarantine/q-a17f4357a1466857.bin
```

The result must equal the `sha256` in the log. If it does not, the file was
changed after it was stored.

Read the file as text with a viewer, never by pasting it into a model or a
tool that follows instructions. It may contain exactly the kind of text the
check was built to stop.

## Points worth noticing

- **The chain proves the log was not edited. It does not prove it is
  complete.** Someone with write access could delete the whole file and
  start a new valid chain. Keep the log where the process running the model
  cannot write to it, or copy the latest `entry_hash` somewhere else now and
  then.
- **Only quarantines are logged.** Rejections (exit 1) go to stderr. If you
  want those kept too, redirect stderr to a file, as the
  [shell example](Example-Shell-Script-Gate) does.
