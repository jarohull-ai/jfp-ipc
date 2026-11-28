# Limits

What `jfp-ipc` does not do. Read this before relying on it.

**It does not make a model safe.** It decides whether to trust one reply.
Exit 0 means "passed every check", not "correct" and not "harmless".

**The injection detector is a heuristic.** It looks for common, plainly
written phrases such as "ignore previous instructions". It misses attacks
that are paraphrased, translated, encoded or split across sentences. Add
your own phrases or plug in a classifier through the `Detector` trait; see
[Rust library](Example-Rust-Library).

**A cited source proves the tool ran, not that the answer is right.** The
engine checks that every cited trace exists and succeeded. It cannot check
that the answer actually follows from that tool's output.

**Correct answers can still be rejected.** Small models often break the
format. That ends in exit 1, which is safe but means a retry. In our tests,
4 of 6 replies from 3-4B models were fully valid.

**The audit chain detects edits, not a full rewrite.** Someone with write
access could replace the whole log with a new valid chain. Keep the log out
of reach of the process that runs the model.

**One writer per audit log.** Several `jfp-verify` processes writing to the
same log at the same moment are not coordinated.

**Not a sandbox.** It does not run tools or isolate anything. Your program
still decides what the model is allowed to trigger.

**Early prototype.** Version 0.2.1. The protocol may change before 1.0. Pin
a tag if you depend on it.

To report a way around the checks, see
[SECURITY.md](https://github.com/jarohull-ai/jfp-ipc/blob/main/SECURITY.md).
