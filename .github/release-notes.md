`jfp-verify` checks a language model's reply before your program acts on it.
It accepts the reply (exit 0), rejects it (exit 1), or quarantines a
suspected prompt injection (exit 2).

## Downloads

| System | File |
|---|---|
| Linux (x86_64, static) | `jfp-verify-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Windows (x86_64) | `jfp-verify-<version>-x86_64-pc-windows-msvc.zip` |
| macOS (Apple Silicon) | `jfp-verify-<version>-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `jfp-verify-<version>-x86_64-apple-darwin.tar.gz` |

Each archive contains the binary, the example frames, the model prompt and
the JSON Schema. `SHA256SUMS` lists the checksums.

## Try it

```sh
tar xzf jfp-verify-*.tar.gz && cd jfp-verify-*/
./jfp-verify --call-id call-001 --traces examples/traces.json < examples/a_completed.json
echo "exit: $?"
```

On Windows (PowerShell):

```powershell
Get-Content examples\a_completed.json | .\jfp-verify.exe --call-id call-001 --traces examples\traces.json
echo "exit: $LASTEXITCODE"
```

## The binaries are not signed

- **macOS** blocks unsigned downloads. After unpacking, run
  `xattr -d com.apple.quarantine jfp-verify`.
- **Windows** may show a SmartScreen warning. Choose "More info", then
  "Run anyway", or build from source with `cargo build --release`.

Check the download against `SHA256SUMS` first.

## Status

Early prototype. The protocol is `JFP-IPC/0.2` and may change. See the
README for what the checks cover and, just as important, what they do not.
