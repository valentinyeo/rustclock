# Config Precedence & Key Redaction

## Sub-features
- Env vars (`MULTICLOCK_URL`, `MULTICLOCK_API_KEY`) override `config.txt` per field
- Config file fallback: `MULTICLOCK_CONFIG`, `%APPDATA%\multiclock\config.txt`, or `~/.config/multiclock/config.txt`
- `ApiKey` redacts secrets in `Debug` output

## How to get to it (user POV)
Export `MULTICLOCK_URL` and `MULTICLOCK_API_KEY` or place them in `%APPDATA%\multiclock\config.txt`.

## Driving it with verify.py
`verify.py` exercises env-var config and verifies mutations include `X-API-Key` without echoing the secret to stdout.

## Gotchas
- Trailing slashes on `MULTICLOCK_URL` are stripped automatically.
