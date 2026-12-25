# CLI Batch, Edit, Log, Summary & Export

## Sub-features
- `pause-all`, `resume-all` / `start-all`
- `edit <id> [--desc] [--notes] [--rate]`
- `log <client> <task> <rate> <mins> [--date] [--notes]`
- `summary --from --to [--group]` and `export --from --to [--client]`
- `clients` listing with default hourly rates

## How to get to it (user POV)
Run `multiclock summary --from 2026-01-01 --to 2026-01-31` or `multiclock edit <prefix> --rate 175`.

## Driving it with verify.py
`verify.py` drives every batch, edit, log, summary, export, and clients command against the live local mock server and asserts query encoding and formatted output.

## Gotchas
- Query parameters (`--client`, `--from`, `--to`) are percent-encoded before hitting the API.
