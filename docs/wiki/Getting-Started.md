# Getting Started

## 1. Download

Get the archive for your system from the
[Releases page](https://github.com/jarohull-ai/jfp-ipc/releases):

| System | Archive |
|---|---|
| Linux (any distribution, x86_64) | `...-x86_64-unknown-linux-musl.tar.gz` |
| Windows (x86_64) | `...-x86_64-pc-windows-msvc.zip` |
| macOS, Apple Silicon (M1 and later) | `...-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `...-x86_64-apple-darwin.tar.gz` |

Each archive holds the `jfp-verify` binary, the example frames, the model
prompt and the JSON Schema.

Optional but sensible: check the download against `SHA256SUMS` from the
same release.

```sh
sha256sum -c SHA256SUMS --ignore-missing      # Linux
shasum -a 256 -c SHA256SUMS --ignore-missing  # macOS
```

## 2. Unpack

Linux and macOS:

```sh
tar xzf jfp-verify-v0.2.1-*.tar.gz
cd jfp-verify-v0.2.1-*/
```

On macOS, the binary is not signed, so the system blocks it at first. Clear
the download flag once:

```sh
xattr -d com.apple.quarantine jfp-verify
```

On Windows, unzip the archive. If SmartScreen warns you, choose
"More info", then "Run anyway".

## 3. First run

From inside the unpacked folder:

```sh
./jfp-verify --call-id call-001 --traces examples/traces.json < examples/a_completed.json
echo "exit: $?"
```

You should see the verified frame and `exit: 0`.

Now a reply that hides an injection:

```sh
./jfp-verify --call-id call-001 --traces examples/traces.json < examples/e_injection_unreported.json
echo "exit: $?"
```

You should see an audit record and `exit: 2`. The suspicious text itself is
never printed.

Windows (PowerShell):

```powershell
Get-Content examples\a_completed.json | .\jfp-verify.exe --call-id call-001 --traces examples\traces.json
echo "exit: $LASTEXITCODE"
```

## 4. Put it on your PATH (optional)

So the examples on this wiki can call `jfp-verify` from anywhere.

Linux and macOS:

```sh
mkdir -p ~/.local/bin && cp jfp-verify ~/.local/bin/
```

Make sure `~/.local/bin` is in your `PATH`.

## Building from source instead

You need Rust (stable).

```sh
git clone https://github.com/jarohull-ai/jfp-ipc
cd jfp-ipc
cargo build --release --bin jfp-verify
cargo test
```

The binary is at `target/release/jfp-verify`.

Next: [How It Works](How-It-Works).
