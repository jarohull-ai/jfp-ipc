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
