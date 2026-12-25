---
name: formal-verify-multiclock
description: Exhaustive power-aware polling verification and property-based checks for multiclock-rs earnings monotonicity, prefix resolution uniqueness, query encoding safety, and API key redaction.
---

# Formal Verification for multiclock-rs

## Covered Properties

1. **Power-aware polling (`PollMode::resolve`):** Exhaustive check across all 16 combinations of `(display_on, system_awake, popup_visible, on_battery)` proves polling halts completely (`None`) whenever display is off or system is suspended, and selects exact AC/battery/active intervals otherwise.
2. **Earnings monotonicity & non-negativity (`earned_amount`):** For all rates `0..10_000` and non-negative durations, earned amount is finite, non-negative, and monotonic in elapsed time.
3. **Timer prefix uniqueness (`resolve_timer_prefix`):** Resolves iff exactly one timer matches the prefix; rejects 0 matches or ambiguous multi-matches.
4. **Secret redaction (`Config` / `ApiKey`):** `Debug` formatting never contains the raw API key.
5. **Query parameter encoding (`percent_encode_query`):** Output is strictly safe ASCII graphic bytes with zero unescaped `&`, `=`, or `?`.

## Tool & Scope

- **Tool:** Rust `proptest` (512 random cases per property) + exhaustive 16-state table check on real Rust domain modules (`tests/formal_invariants.rs`).
- **Bounds & Exclusions:** Does not model remote Cloudflare D1 database transactions or clock skew between server and client.

## How to Run

On GitHub Actions (never on shared VPS hosts):

```sh
cargo test --test formal_invariants
python3 .claude/skills/formal-verify-multiclock/scripts/check-mutation.py
```

## Mutation Proof

`check-mutation.py` runs `cargo test --test formal_invariants --features break-invariant`, which causes `earned_amount` to return `-1.0`, proves the formal verifier FAILS with a counterexample, and confirms the clean code PASSES.

## Coverage Record

- Files: `src/core/model.rs`, `src/core/config.rs`, `src/core/client.rs`
- Sync status: audited after rustfmt + Windows tray constant/HPOWERNOTIFY fixes (zero behavioral change)
