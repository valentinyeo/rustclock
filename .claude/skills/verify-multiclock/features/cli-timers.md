# CLI Timers & Prefix Resolution

## Sub-features
- `start`, `list`, `list --json`, `pause`, `resume`, `stop`, `archive`, `unarchive`
- Short UUID prefix resolution with clear ambiguity and not-found errors
- Proper JSON escaping via `serde_json` for quotes and Unicode in tasks/notes

## How to get to it (user POV)
Set `MULTICLOCK_URL` and `MULTICLOCK_API_KEY`, then run `multiclock start "Acme" "Feature work" 150`.

## Driving it with verify.py
`verify.py` launches an ephemeral local HTTP mock server and executes every timer lifecycle command against it, asserting exact REST paths, methods, and `X-API-Key` headers.

## Gotchas
- No hardcoded private server URL exists; `MULTICLOCK_URL` must be configured via env or `config.txt`.
