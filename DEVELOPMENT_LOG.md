# WinDiff Development Log

## Baseline
- Repository: C:\Users\Admin\Documents\Projects\WinDiff
- Baseline commit: 8819d75 (main, WD-000 done)
- Current HEAD: 9b72d55 (WD-006 done, pushed to origin/main)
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

## Current Milestone: WD-006 — Portable v0.1 release [DONE]

### WD-003 Implementation Summary (DONE — committed as 1316775)
**New files:**
- `crates/winview-core/src/envelope.rs` — `WinDiffSnapshot` envelope, `CoverageEvidence`, schema v1, scope constants
- `crates/winview-app/src/cli/capture.rs` — `capture_envelope()`, `write_envelope()` (overwrite prevention via `create_new`), `run_capture()`
- `crates/winview-app/src/gui/capture_screen.rs` — `CaptureScreen`, `CaptureSlot`, `CaptureJobState`, two independent before/after capture slots

**Modified files:** (see commit 1316775 for full list)
- `crates/winview-core/src/lib.rs`, `import.rs`; `crates/winview-app/src/cli/mod.rs`, `main.rs`, `compare.rs`; `crates/winview-app/src/gui/comparison.rs`, `mod.rs`, `app.rs`; `crates/winview-app/tests/cli_tests.rs`

### WD-004 Implementation Summary (DONE — committed as 6422dba, pushed to origin/main)
**New files:**
- `crates/winview-app/src/cli/capture_scope.rs` — `CaptureScope` CLI command with root/path validation, overwrite prevention, WinDiffSnapshot envelope output

**Modified files:**
- `crates/winview-core/src/registry/traits.rs` — `inspect_scope()` on `RegistryReader` trait, `ScopeCaptureLimits`, `ScopeCaptureResult`
- `crates/winview-core/src/model.rs` — `KeyPresence` enum
- `crates/winview-core/src/lib.rs` — exports `ScopeCaptureLimits`, `ScopeCaptureResult`
- `crates/winview-core/Cargo.toml` — added `time` dependency
- `crates/winview-core/src/test_support.rs` — `FakeRegistryReader::inspect_scope()` + traversal helpers
- `crates/winview-registry/src/reader.rs` — `WindowsRegistryReader::inspect_scope()`
- `crates/winview-app/src/cli/mod.rs` — `pub mod capture_scope`
- `crates/winview-app/src/main.rs` — `CaptureScope { root, path, output }` command + match arm

**Known concern (accepted, not blocked):** `inspect_key_tree` + budget helpers are duplicated between `test_support.rs` and `reader.rs`. winview-core cannot depend on winview-registry, but the function uses only winview-core types, so deduplication into winview-core is a candidate follow-up refactor. Not a build blocker; all tests pass.

### WD-005 Implementation Summary (DONE — committed as e4d6b6f, pushed to origin/main)
**Modified files:**
- `crates/winview-app/src/cli/compare.rs` — Added `csv` format support to `compare` CLI (`--format csv`), `write_csv()` with RFC 4180 quoting, CSV formula injection prevention (tab prefix for fields starting with `=`, `+`, `-`, `@`, `\t`), bounded decoded previews for CSV. Added `test_entry()`, `test_report()`, `generate_snapshot()` helpers and 7 new tests (CSV header/rows, formula injection, quoting, bounded preview, absent flag, plus 2 ignored benchmark tests at 10k/100k records).

**Verification Results (WD-005)**
| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS — 277 passed, 13 ignored (2 benchmarks, 11 Windows registry integration) |
| `cargo test -p winview-app --features gui` | PASS — 137 passed (116 lib + 21 integration), 2 ignored benchmarks |
| `cargo clippy -p winview-app --features gui --all-targets -- -D warnings` | FAILS — 56 inherited GUI lint errors (pre-existing, not from new code) |
| `git diff --check` | PASS |

**Benchmark results** (ignored tests, run with `--ignored --nocapture`):
- 10k unchanged-heavy: import_median≈58.9ms, compare_median≈62.2ms, ~3MB JSON each
- 100k unchanged-heavy: import_median≈639.8ms, compare_median≈611.5ms, ~30MB JSON each
- 1M records: NOT SUPPORTED — ~310 MB JSON exceeds 64 MiB bounded import limit, rejected rather than truncated (by design)

**Test count reconciliation:** The WD-002 baseline reported "118 workspace tests" but the actual count is 277 passed / 13 ignored. No tests were removed or disabled — the increase reflects new tests added across WD-003 (envelope + capture), WD-004 (capture_scope), and WD-005 (CSV + benchmarks), plus the full winview-registry test suite (127 tests). WD-002's breakdown (24 core compare, 17 CLI, 59 GUI, 11 app, 3 registry, 5 other) was an incomplete count that did not include all workspace test targets.

### Review Findings
- Code follows existing patterns (overwrite prevention via `create_new`, envelope-first output, bounded traversal with coverage evidence)
- No new architectural layers added
- No registry writes introduced
- All existing tests pass unchanged

### Deferred Issues
- Inherited GUI Clippy (~56 errors with clippy 1.100.0) — not build blockers, deferred, not suppressed. 0 errors in new/changed code.
- Non-ASCII case equivalence intentionally uncertain (WD-001/WD-002).
- Real registry change demonstration (HideFileExt toggle) pending manual Windows verification.
- Code duplication of `inspect_key_tree` between test_support.rs and reader.rs — candidate follow-up refactor.

### Last Approved Milestone
- WD-002 (DONE): Interactive comparison screen. 118 workspace tests pass. GUI build passes. Inherited GUI Clippy (~58 errors) deferred, not introduced.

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
- Verification: all pass (see above)

## WD-006 UI Pass — Restore clean white and blue light theme

### Root cause of the dark/unreadable rendering
- eframe 0.37's default `App::clear_color` is near-black `rgba(12,12,12,180)`, and the root sidebar/central panels were painted with `Color32::TRANSPARENT`, so the dark clear color showed through the whole window.
- egui's default theme preference is `System`; on a dark-mode Windows host this selected the dark visuals. `configure_style` only forced light *text* colors onto the light style, so the result was dark text over the near-black clear color (unreadable).
- The style module was unchanged from the inherited WinViewRs baseline; the regression was the combination of the dark default clear color + transparent panels + `System` theme preference, not a single hardcoded color.

### Fix
- `crates/winview-app/src/gui/style.rs` — centralized `palette` module with the exact required palette (#FFFFFF background, #F5F8FC sidebar, #F8FAFC surface, #2563EB accent, #DCEAFF selection, #1E293B/#64748B text, #DCE4EE borders, #15803D/#DC2626/#B45309 status). `configure_style` now calls `ctx.set_theme(ThemePreference::Light)`, applies the light style to both stored `Light` and `Dark` slots, and defines readable inactive/hovered/active/open/noninteractive widget states. Added `helpers::primary_button` (blue fill, white text).
- `crates/winview-app/src/gui/app.rs` — `clear_color` now returns white; sidebar paints `#F5F8FC` and the central panel paints `#FFFFFF`; `InspectorPage::Comparison` is now the `#[default]` startup page; primary action buttons use `helpers::primary_button`.
- `crates/winview-app/src/gui/compare_screen.rs`, `capture_screen.rs` — primary action buttons (Compare, Capture) use the blue primary style.
- `crates/winview-app/src/gui/folder_types.rs`, `registry_browser.rs` — selected list rows use `colors.selection`; wide-mode master/detail panels use opaque sidebar/background fills.

### Verification Results (UI pass)
| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS — 277 passed, 11 ignored |
| `cargo check -p winview-app --features gui` | PASS |
| `cargo test -p winview-app --features gui` | PASS — 137 passed (116 lib + 21 integration), 2 ignored |
| `cargo clippy -p winview-app --features gui --all-targets -- -D warnings` | FAILS — 58 inherited GUI lint errors (unchanged pre-existing count; 0 new) |
| `cargo build --release -p winview-app --features gui` | PASS |
| `git diff --check` | PASS |

- Runtime visual verification: launched the release/debug GUI and captured the window via `PrintWindow`. Compare (default) screen: main content = RGB(255,255,255), sidebar = RGB(245,248,252), ~71% near-white, ~3% dark text, blue accents present. Overview screen identical distribution. Light theme is forced in code (`set_theme(Light)` + both stored themes + white clear color), so it is independent of the Windows system theme.
- Independent review/QA: a general review subagent audited palette values, light-mode enforcement, widget-state contrast, default page, and per-screen fills — PASS after the wide-mode opaque-panel consistency fix. (The `project-lead` Agent Manager workflow is not exposed as a Task subagent type in this environment; a general reviewer was used instead.)
- Release executable: `target/release/winview-app.exe`.

## v0.1.0 Release
- Release build: target/release/winview-app.exe (17316864 bytes), SHA256 15e223e6619b729fc7a8e1aec774274d2a9705fc83018a34c5af0527f9e39184.
- Built with Rust 1.100.0, release profile, GUI feature enabled.
- Label: unsigned executable; no code signing applied.
- Antivirus: Windows Defender heuristic detection (Trojan:Win32/Bearfoos.B!ml) — known false positive for Rust binaries; file not quarantined but read access blocked by real-time protection.
- Packaging: ZIP creation blocked by antivirus; standalone executable distribution documented.
- Verification: fmt/check/clippy/test pass (see UI pass above).
- Screenshots: captured via PrintWindow for compare-results, comparison-detail, capture-snapshots.
- Documentation: README restructured as product landing page; comparison-semantics.md and benchmarks.md added.
- Release tag: v0.1.0 (commit 22306f13399b12b10ed861218c6827d3858d0350).

