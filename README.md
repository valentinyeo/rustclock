# multiclock-rs

Rust rewrite of the Multi-Clock time-tracker CLI (`multiclock`) and power-aware Windows system tray companion (`multiclock-tray`).

## Configuration

Set environment variables or place them in `%APPDATA%\multiclock\config.txt` (Windows) or `~/.config/multiclock/config.txt` (Linux/macOS):

```ini
MULTICLOCK_URL=https://clock.example.com
MULTICLOCK_API_KEY=your-api-key
```

## Features (100% parity + improvements)

- **CLI (`multiclock`):** `list [--json]`, `start`, `stop`, `pause`, `resume`, `pause-all`, `resume-all`/`start-all`, `archive`, `unarchive`, `edit`, `log`, `summary`, `export`, `clients`, `--doctor`.
- **Windows Tray (`multiclock-tray`):** Power-aware `SetCoalescableTimer` polling (5s active popup, 60s AC idle, 5m battery idle, suspended on display-off/sleep), EcoQoS throttling, cached green digit badge icons, owner-drawn timer cards, inline edit panel, and desktop notifications.
- **Improvements:** Proper JSON serialization (no injection on quotes/newlines), per-field env-over-file config resolution, redacted `ApiKey` Debug formatting, percent-encoded query strings, and zero hardcoded private domains.

## Downloads

Pre-built Windows (`multiclock-windows-x64.exe`, `multiclock-tray-windows-x64.exe`) and Linux (`multiclock-linux-x64`) binaries with `SHA256SUMS.txt` are published on [GitHub Releases](https://github.com/valentinyeo/multiclock-rs/releases).

## Verification

- Functional verification skill: `.claude/skills/verify-multiclock/SKILL.md`
- Formal verification skill: `.claude/skills/formal-verify-multiclock/SKILL.md`
