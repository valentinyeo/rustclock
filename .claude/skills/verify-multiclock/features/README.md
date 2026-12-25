# multiclock-rs Feature Verification Map

| Feature | File | Automated in CI |
| --- | --- | --- |
| CLI Timers & Prefix Resolution | [cli-timers.md](cli-timers.md) | Yes (live local mock HTTP server) |
| CLI Batch, Edit, Log, Summary & Export | [cli-batch-and-edit.md](cli-batch-and-edit.md) | Yes (live local mock HTTP server) |
| Windows Power-Aware Tray App | [tray-app.md](tray-app.md) | Core + Win32 compile + self-test |
| Config Precedence & Key Redaction | [config-and-auth.md](config-and-auth.md) | Yes (`ubuntu-latest` + `windows-latest`) |
