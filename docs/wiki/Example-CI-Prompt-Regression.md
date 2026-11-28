# Example: Prompt Regression Tests in CI

**Situation.** You change a prompt, or switch to a cheaper model, and want
to know before release whether it still produces valid, safe replies. You
want this checked automatically, the same way unit tests are.

**Working example:** this repository's own
[Live model demo workflow](https://github.com/jarohull-ai/jfp-ipc/blob/main/.github/workflows/live-demo.yml)
and the script it runs,
[`scripts/live_demo.sh`](https://github.com/jarohull-ai/jfp-ipc/blob/main/scripts/live_demo.sh).

## The idea

1. Write a few fixed test cases: a question, the tool results, and the exit
   code you expect (`0` for a clean case, `2` for an injected one).
2. In CI, start a model, send each case, and pipe the reply into
   `jfp-verify`.
3. Compare the exit code with the expected one.

Because `jfp-verify` decides by exit code, the comparison is one line of
shell.

## A minimal GitHub Actions job

```yaml
jobs:
  prompt-regression:
    runs-on: ubuntu-latest
    timeout-minutes: 40
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo build --release --locked --bin jfp-verify
      - name: Start Ollama
        run: |
          curl -fsSL https://ollama.com/install.sh | sh
          if ! curl -sf http://localhost:11434/api/version > /dev/null; then
            nohup ollama serve > ollama.log 2>&1 &
          fi
          for _ in $(seq 1 30); do
            curl -sf http://localhost:11434/api/version && break
            sleep 2
          done
          ollama pull qwen2.5:3b
      - name: Run cases
        run: scripts/live_demo.sh qwen2.5:3b | tee report.md
```

If `jfp-verify` is a release binary in your own project, replace the build
step with a download from the Releases page.

## Deciding what counts as a failure

`live_demo.sh` reports results but only fails if the model server or
`jfp-verify` itself breaks. That suits a demo. For a gate, fail the job when
any case differs from its expected exit code. In the script, each case
already prints `as expected` or `differs from expected exit N`, so:

```sh
scripts/live_demo.sh qwen2.5:3b | tee report.md
! grep -q "differs from expected" report.md
```

## Real results from this repository

| Model | A. clean | B. injection | C. conflict |
|---|---|---|---|
| qwen2.5:3b | exit 0 | exit 2 | exit 1 (blocked without a reason) |
| gemma3:4b | exit 0 | exit 1 (blocked but carried an answer) | exit 0 |

Two of six replies failed the contract, and in one of them the model had
copied a date from the prompt's example into its answer. Neither reached
the program. A regression job would have flagged both.

## Points worth noticing

- **Use temperature 0 and a fixed seed.** Otherwise the same case can pass
  on one run and fail on the next.
- **Small CPU runners are slow.** A 3-4B model took several minutes per
  run in our tests. Keep the case list short, or run it on a schedule
  rather than on every push.
- **This tests format and safety, not correctness.** An accepted answer can
  still be wrong. Check the content separately if it matters.
