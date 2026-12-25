# Windows Power-Aware Tray App

## Sub-features
- EcoQoS throttling and `SetCoalescableTimer` adaptive polling (5s active, 60s AC idle, 5m battery idle, suspended on display-off/sleep)
- Cached 16x16 alpha-composited green count badge icons (0 = clock, 1..9 cached)
- Owner-drawn timer cards, Running Timers / New Timer tabs, double-click inline Edit panel, Open Dashboard, Restart, Exit

## How to get to it (user POV)
Launch `multiclock-tray.exe` on Windows, click the tray icon to open the popup, or right-click for dashboard/restart/exit.

## Driving it with verify.py
`verify.py` drives `multiclock-tray --version`, `--doctor`, and `--self-test` on both Linux and Windows CI runners, and `formal_invariants.rs` exhaustively checks all 16 `PollMode` combinations.

## Gotchas
- Interactive Win32 tray shell icons require a live Windows Explorer desktop.
