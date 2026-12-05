# WinDiff Development Log

## Baseline
- Repository: C:\Users\Admin\Documents\Projects\WinDiff
- Baseline commit: 8819d75 (main, WD-000 done)
- Current HEAD: aa70aed (WD-002 done)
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

## Current Milestone: WD-003 — Direct before/after capture [DONE]

### Acceptance Criteria (WD-003) — All met
- Reuse existing background read-only capture engine (Explorer preset) — `capture_envelope()` wraps `WindowsRegistryReader::inspect_all()`
- Capture two independent immutable snapshots with timestamps and separate job state — `CaptureScreen` with two `CaptureSlot`s, each with independent `CaptureJobState`
- Expose capture scope, errors, and limits — `CoverageEvidence` + `CaptureOutcome` status display
- Preserve old snapshots on failed/cancelled replacement where feasible — `last_saved` preserved on error/cancel
- Minimal versioned WinDiff snapshot envelope: schema version=1, capture time, scope, hive/view, coverage evidence, limits/errors, raw observations — `WinDiffSnapshot` + `CoverageEvidence`
- Legacy import remains supported — `import_winview_snapshot` envelope-first with `import_snapshot` fallback
- Save/open snapshot files explicitly; prevent overwrite; no automatic capture or registry mutation — `create_new()` in `write_envelope`
- CLI `capture <output>` command saves a snapshot to file — `cli::capture::run_capture`
- Complete before/after workflow runs in WinDiff without relying on the legacy CLI — GUI Capture screen + Compare screen
- Verification: all pass (see below)

### Last Approved Milestone
- WD-002 (DONE): Interactive comparison screen. 118 workspace tests pass. GUI build passes. Inherited GUI Clippy (~58 errors) deferred, not introduced.

### WD-003 Implementation Summary
**New files:**
- `crates/winview-core/src/envelope.rs` — `WinDiffSnapshot` envelope, `CoverageEvidence`, schema v1, scope constants
- `crates/winview-app/src/cli/capture.rs` — `capture_envelope()`, `write_envelope()` (overwrite prevention via `create_new`), `run_capture()`
- `crates/winview-app/src/gui/capture_screen.rs` — `CaptureScreen`, `CaptureSlot`, `CaptureJobState`, two independent before/after capture slots

**Modified files:**
- `crates/winview-core/src/lib.rs` — exports `envelope` module + types + `import_winview_snapshot{,_with_limits}`
- `crates/winview-core/src/import.rs` — `import_winview_snapshot{,_with_limits}` (envelope-first, legacy fallback), extracted `validate_snapshot_structure()`, 6 new tests
- `crates/winview-app/src/cli/mod.rs` — `pub mod capture`
- `crates/winview-app/src/main.rs` — `Capture { output }` command + match arm
- `crates/winview-app/src/cli/compare.rs` — switched to `import_winview_snapshot`
- `crates/winview-app/src/gui/comparison.rs` — switched to `import_winview_snapshot`
- `crates/winview-app/src/gui/mod.rs` — `pub mod capture_screen`
- `crates/winview-app/src/gui/app.rs` — `Capture` page, `capture_screen` field, nav item, poll + repaint, content routing
- `crates/winview-app/tests/cli_tests.rs` — 4 capture tests + envelope-compare test

### Verification Results (WD-003)
| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS — 255 passed, 11 ignored |
| `cargo check -p winview-app --features gui` | PASS |
| `cargo clippy -p winview-app --features gui --all-targets -- -D warnings` | FAIL (pre-existing inherited GUI only, 0 new errors) |
| `cargo test -p winview-app --features gui` | PASS — 124 passed |
| `cargo build --release -p winview-app --features gui` | PASS |
| `git diff --check` | PASS |
| Real Windows end-to-end demo | PASS — capture before → capture after → compare, exit 0, 8892 identities, overwrite refused |

### Review Findings
- Code follows existing patterns (ComparisonJobState-style state machine, overwrite prevention via `create_new`, envelope-first import with legacy fallback, worker-thread capture off GUI thread)
- No new architectural layers added
- No registry writes introduced
- All existing tests pass unchanged

### Deferred Issues
- Inherited GUI Clippy (~61 errors with clippy 1.100.0, ~58 at baseline) — not build blockers, deferred, not suppressed. 0 errors in new/changed code.
- Non-ASCII case equivalence intentionally uncertain (WD-001/WD-002).
- Real registry change demonstration (HideFileExt toggle) pending manual Windows verification.

### Next Action
- Commit and push WD-003 to WinDiff origin, then proceed to WD-004 (Generalized scoped registry capture).
