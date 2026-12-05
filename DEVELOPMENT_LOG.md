# WinDiff Development Log

## Baseline
- Repository: C:\Users\Admin\Documents\Projects\WinDiff
- Baseline commit: 8819d75 (main, WD-000 done)
- Current HEAD: 6422dba (WD-004 done, pushed to origin/main)
- Origin: WinDiff; upstream: WinViewRs (no pushes to WinViewRs)
- Roadmap: ROADMAP.md (authoritative)
- Project instructions: AGENTS.md

## Model Configuration (global, zero cost)
All agents pinned to `kilo/kilo-auto/free` (Kilo Auto Free).
- Project Lead: kilo/kilo-auto/free
- Software Engineer: kilo/kilo-auto/free
- Code Reviewer: kilo/kilo-auto/free
- QA Engineer: kilo/kilo-auto/free
No paid fallback authorized. If Auto Free is unavailable/rate-limited: pause, preserve progress, report.

## Current Milestone: WD-005 — Useful reports and benchmark decision [DONE — committed as <SHA>, pushed to origin/main]

### WD-005 Implementation Summary (DONE)
**Modified files:**
- `crates/winview-app/src/cli/compare.rs` — Added `csv` format support to `compare` CLI (`--format csv`), `write_csv()` with RFC 4180 quoting, CSV formula injection prevention (tab prefix for fields starting with `=`, `+`, `-`, `@`, `\t`), bounded decoded previews for CSV. Added `test_entry()`, `test_report()`, `generate_snapshot()` helpers and 7 new tests (CSV header/rows, formula injection, quoting, bounded preview, absent flag, plus 2 ignored benchmark tests at 10k/100k records).

**Verification Results (WD-005)**
| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS — 40 passed, 2 ignored (benchmarks) |
| `cargo test -p winview-app --features gui` | PASS — 116 lib + 21 integration = 137 passed |
| `git diff --check` | PASS |

**Benchmark results** (ignored tests, run with `--ignored --nocapture`):
- 10k unchanged-heavy: import_median≈52.7ms, compare_median≈37.8ms, ~3MB JSON each
- 100k unchanged-heavy: import_median≈557ms, compare_median≈498ms, ~30MB JSON each

**Acceptance criteria met:**
- `--format csv` supported alongside `text` and `json`; unsupported format still returns exit code 2
- CSV output is RFC 4180 quoted; CSV formula injection prevented via tab prefix guard
- Large synthetic fixtures generated via `generate_snapshot()` helper (10k/100k records)
- Performance benchmark tests measure import + comparison separately, 3 runs each (median)
- Decision gate: correctness demonstrated, performance is credible for v0.1 scope

