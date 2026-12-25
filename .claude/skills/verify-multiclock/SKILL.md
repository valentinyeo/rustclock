---
name: verify-multiclock
description: Drive the compiled multiclock CLI and multiclock-tray binaries end-to-end against a real local mock HTTP server, proving every REST endpoint, auth header, prefix resolution, and tray self-test.
---

# Verify multiclock-rs

## Launch

Build the release binaries on GitHub Actions (`ubuntu-latest` or `windows-latest`):

```sh
cargo build --release
```

Do not build locally on shared VPS hosts.

## Doctor

```sh
target/release/multiclock --doctor
target/release/multiclock-tray --doctor
```

Expected: exit code `0`, stdout starting with `ok version=`.

## Drive

```sh
python3 .claude/skills/verify-multiclock/scripts/verify.py --bin-dir target/release
```

The harness starts an isolated local Python HTTP mock server on `127.0.0.1:0` (ephemeral port), drives the real `multiclock` binary through `start`, `list`, `list --json`, `pause`, `resume`, `edit`, `pause-all`, `resume-all`, `archive`, `unarchive`, `stop`, `log`, `summary`, `export`, and `clients`, asserts exact HTTP methods/paths/`X-API-Key` headers and CLI output, and drives `multiclock-tray --self-test`.

## Evidence

Proof report is written to `artifacts/verify-evidence/verify-report.json` with every HTTP request captured by the mock server and every CLI transcript.

## Cleanup

The mock HTTP server shuts down in a `finally` block; `artifacts/verify-evidence/verify-report.json` persists.

## Helpers

- `.claude/skills/verify-multiclock/scripts/verify.py`
- `.claude/skills/verify-multiclock/features/README.md`
