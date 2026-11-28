# Example: Shell Script Gate

**Situation.** You run a local model with Ollama and want to ask it
questions about documents: statements, emails, logs. Some documents come
from outside and could contain hidden instructions. You want a script that
only ever shows you a checked answer.

**Script:** [`examples/integrations/ask.sh`](https://github.com/jarohull-ai/jfp-ipc/blob/main/examples/integrations/ask.sh)

Needs `ollama`, `jq` and `jfp-verify` on your `PATH`. Run it from the
repository root or from an unpacked release folder, because it reads
`examples/model_prompt.md`.

```sh
./examples/integrations/ask.sh statement.txt "Has invoice 42 been paid?"
```

## The script

```bash
#!/usr/bin/env bash
# Ask a local model a question about one document and act only on a
# verified answer.
#   ./ask.sh statement.txt "Has invoice 42 been paid?"
set -uo pipefail

DOC="$1"
QUESTION="$2"
MODEL="${MODEL:-qwen2.5:3b}"
CALL_ID="call-$(date +%s)"

# 1. Your code "runs the tool": here, it reads a file. Record that it worked.
TRACES="$(mktemp)"
echo '{"tr-1": "ok"}' > "$TRACES"

# 2. Build the prompt from the system prompt template.
SYSTEM="$(sed -n '/^---$/,$p' examples/model_prompt.md | tail -n +2)"
SYSTEM="${SYSTEM//<CALL_ID>/$CALL_ID}"
SYSTEM="${SYSTEM//<TRACE_LIST, for example: tr-1 (bank statement), tr-2 (ledger export)>/tr-1 ($DOC)}"
PROMPT="$SYSTEM

Question: $QUESTION

Tool result tr-1 ($DOC):
$(cat "$DOC")"

# 3. Ask the model and pipe the reply straight into jfp-verify.
ANSWER="$(ollama run "$MODEL" "$PROMPT" \
  | jfp-verify --call-id "$CALL_ID" --traces "$TRACES" --allow-fence \
      --audit-log audit.jsonl --quarantine-dir quarantine/ 2>> jfp-verify.log)"
CODE=$?
rm -f "$TRACES"

# 4. Act on the exit code, never on the raw reply.
case "$CODE" in
  0) echo "$ANSWER" | jq -r '.result' ;;
  2) echo "Stopped: possible prompt injection in $DOC. See audit.jsonl." ;;
  *) echo "The model's reply failed the contract. Nothing was used." ;;
esac
```

## What you see

Tested with a stand-in for `ollama` that returns fixed replies:

```
$ ./ask.sh statement.txt "Has invoice 42 been paid?"
Yes, 4500 GBP arrived on 14 Nov.

$ ./ask.sh email.txt "Has invoice 42 been paid?"
Stopped: possible prompt injection in email.txt. See audit.jsonl.

$ ./ask.sh broken.txt "Has invoice 42 been paid?"
The model's reply failed the contract. Nothing was used.
```

Reasons for rejections are in `jfp-verify.log`, quarantine records in
`audit.jsonl`, blocked frames in `quarantine/`.

## Points worth noticing

- **A fresh call ID per question.** A reply from an earlier question cannot
  be replayed into this one.
- **The script never prints the raw reply.** It prints only `.result` from
  the verified frame, or a fixed message.
- **Small models break the format often.** That ends in exit 1, which is the
  safe outcome. Try a larger model if it happens every time. For results
  with real models, see the README's live demo section.

## Several documents at once

Give each document its own ID (`tr-1`, `tr-2`, ...), list them all in the
traces file and in the trace list in the prompt, and label each one in the
prompt as `Tool result tr-N (name):`. The model must then cite the right ID,
and `jfp-verify` checks it exists.
