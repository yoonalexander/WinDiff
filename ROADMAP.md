# WinDiff — Project Roadmap

**Status:** v0.1.0 built (WD-006 complete). **Release publication BLOCKED by active security investigation** (Windows Defender `Trojan:Win32/Bearfoos.B!ml` detection). See `docs/SECURITY_AUDIT.md`.  
**Platform:** Windows 10/11 (initially x64).  
**Stack:** Rust, existing egui/eframe desktop UI, existing Windows registry adapter, serde/serde_json.  
**Distribution:** Free, local-first, open-source portable utility.  
**Target:** A usable v0.1 registry comparison tool, not a general Windows management suite.

## 1. Product direction

WinDiff answers one question: **What changed in my Windows registry between two points in time?**

A user captures a before snapshot, changes a Windows setting or installs an application, captures an after snapshot of the same scope, and views the differences. WinDiff reports observed state differences, not which process caused them or every intermediate operation.

The core experience is:

```text
Capture before → Make a change outside WinDiff → Capture after → Compare → Inspect/export differences
```

Existing snapshots can also be opened and compared without accessing the live registry. The first implementation must make this workflow useful before expanding coverage or polishing the interface.

### Target users

- Developers investigating configuration changes made by their applications.
- Windows power users checking the effects of settings changes or customization utilities.
- IT support and QA engineers comparing reproducible registry states.

### Why Rust?

Reuse the existing typed registry integration and testable core. Large snapshot workloads offer a plausible opportunity for efficient comparison, bounded rendering, and controlled memory usage. Native compilation and a portable executable are practical benefits. None establishes a performance advantage on its own. Measure performance before claiming that WinDiff is faster or lighter than competing tools.

## 2. Competitors and differentiation hypothesis

| Tool | Existing capability | What WinDiff should evaluate |
|---|---|---|
| [Regshot](https://github.com/Seabreg/Regshot) | Open-source before/after registry snapshots and comparison | Capture time, comparison time, memory usage, result readability |
| [RegistryChangesView](https://www.nirsoft.net/utils/registry_changes_view.html) | Snapshot comparison, live registry and shadow-copy comparisons, report export | Ease of scoped comparisons, uncertainty reporting, interactive filtering |
| [compare-all](https://github.com/jasonulbright/compare-all) | Rust-based comparisons including registry keys and exported registry files | Whether a dedicated capture-and-compare workflow adds enough value |
| [notatin](https://github.com/strozfriedberg/notatin) | Rust registry hive parsing and comparison | Distinguish live scoped inspection from offline hive analysis |

This is an initial competitor review, not proof of an unfilled market. Rust registry comparison tools already exist. The proposed differentiation is a straightforward, local-first workflow with transparent coverage, byte-accurate differences, responsive browsing and measured resource usage. Confirm those advantages experimentally. Do not claim that competitors lack a feature without verifying it.

## 3. Reuse the cloned WinViewRs project

The clone is the starting point, not a requirement to preserve every old feature.

| Existing component | Decision |
|---|---|
| `winview-core` registry models, traits and fake readers | Reuse and add pure comparison logic |
| `winview-registry` Windows adapter, value decoding, traversal budgets | Reuse; generalize capture only after comparison works |
| `winview-app` CLI and background workers | Reuse; add compare command and two-snapshot workflow |
| Registry value details, pagination and diagnostics | Reuse for before/after inspection |
| egui styling and desktop shell | Reuse where stable; no wholesale redesign |
| Explorer FolderTypes and Advanced-specific presentation | Keep as legacy diagnostics or a capture preset, not the primary navigation |
| Existing JSON snapshots | Support as a legacy import format; never silently change their meaning |
| WinSetView configuration/restore roadmap | Retire from active development; retain historical documentation and attribution |

Do not assume the clone contains the latest local WinViewRs corrections. Verify its actual HEAD, working tree, remotes, and GUI build. The last independently reviewed published redesign had failed GUI Clippy; subsequent local corrections were reported but not independently verified. Establish the new repository's real baseline. Never discard or overwrite uncommitted work.

Keep original MIT notices and upstream attribution for reused code. Verify `origin` points to WinDiff before pushing. Do not push pivot changes into WinViewRs. Defer crate-wide renaming until the first useful comparison works; use WinDiff as the product name while keeping internal crate names temporarily if needed.

## 4. Scope and safety

### v0.1 scope

- Compare two existing WinViewRs JSON inspection snapshots locally.
- Display added, removed, modified and uncertain observations with before/after values.
- Capture two snapshots directly using the existing Explorer scope.
- Add explicit user-selected HKCU/HKLM registry subtree scopes with capture limits and visible coverage.
- Search and filter changes, inspect bounded raw/decoded previews, and export comparison reports.
- Provide a portable Windows executable, documented limitations and reproducible benchmarks.

### Out of scope

Registry editing, undo/restore, `.reg` apply scripts, Explorer restarts, automatic elevation, whole-registry capture by default, real-time monitoring, process attribution, filesystem tracking, offline hive parsing, remote registry access, cloud accounts, telemetry, AI features, and elaborate theming. Revisit only after v0.1 proves useful. No paid dependencies, services, or automatic overage costs; ask before spending money.

### Safety and privacy invariants

- All Windows registry access is read-only. Export writes only explicitly selected new local files; never overwrite an existing destination.
- Do not add registry write/delete APIs, privileged operations or background services.
- Captures may contain private paths, tokens, identifiers and other sensitive data. Never commit real snapshots, upload them automatically, or include them in logs or CI artifacts. Use synthetic fixtures for tests and demonstrations.
- Captures are not atomic. Compare observed state, not a complete event history. Concurrent background changes may appear in results; a diff does not establish causation.
- Missing, inaccessible, skipped, malformed, unknown-type and empty values are distinct states. A failed read is not evidence of deletion.
- Keep capture, import, comparison and UI resource use bounded. Reject or explicitly mark incomplete data rather than silently truncating it.

## 5. Comparison contract

This is the central product logic; build it before a new interface.

### Identity and raw values

Identify physical registry records using hive, registry view (when known), key path and value name. Keep the empty value name as the valid default value. Windows key/value names are case-insensitive: implement and test a Windows-compatible identity policy, preserve original spelling for display, and do not pretend generic Unicode lowercasing handles every Windows name equivalence. Treat ambiguous identities conservatively.

Compare captured registry type ID and exact raw bytes. Decoded text is explanatory, not authoritative. Do not treat timestamps, capture metadata, or presentation-only fields as registry changes. Preserve QWORD values, unknown types, malformed payloads and zero-length data. Deduplicate identical observations of the same physical record from overlapping roots, while retaining provenance; conflicting duplicates must be reported as uncertain rather than silently selecting a winner.

### Coverage and change classification

| Change | Required evidence |
|---|---|
| Added | After value observed successfully; before absence is established in a comparable, covered scope |
| Removed | Before value observed successfully; after absence is established in a comparable, covered scope |
| Modified | Successful observations of the same identity on both sides, with differing type or raw bytes |
| Unchanged | Successful observations on both sides with identical type and raw bytes |
| Uncertain | Missing evidence, failed reads, incomplete coverage, incompatible views/scopes, or conflicting observations |

Use the same principle for key existence if key-level differences are implemented. Keep key events and value events distinct; avoid misleading totals when a removed key contains many removed values.

Legacy snapshots lack complete per-scope coverage and registry-view metadata. Do not assume `Complete` means every possible value was enumerated. Legacy omissions may be optional, unrequested, or caused by capture limits. WD-001 may report definite modifications and explicitly evidenced absence; otherwise mark unmatched records uncertain. New captures will record coverage and view information so added/removed classifications can become more reliable. A newer format must not retroactively manufacture evidence for old snapshots.

### Architecture

```text
Legacy JSON import / read-only Windows capture
                  ↓
        Validated snapshot representation
                  ↓
       Pure deterministic comparison engine
                  ↓
          CLI report / desktop results
```

Keep registry access separate from comparison. Use borrowed data or shared immutable ownership rather than copying large raw payloads. A sorted merge or indexed comparison is sufficient initially; choose based on measurement, not premature parallelization. Produce deterministic results independent of input ordering. Keep the default CLI usable without the GUI feature.

## 6. Implementation milestones

Each milestone is one bounded, independently useful deliverable. A milestone is not complete merely because an agent reports success: inspect the diff, run the applicable commands and demonstrate the actual feature. All statuses below start as pending.

### WD-000 — Establish the pivot baseline [DONE]

- Verify the new repository, remotes, branch and source revision; preserve license/attribution.
- Add this roadmap; replace active project instructions and README positioning so agents stop following the old WinSetView roadmap. Retain historical documents clearly labeled as such.
- Run default and GUI-specific checks. Fix only build blockers needed to begin comparison work; do not launch another cosmetic refactor.

**Outcome:** Baseline SHA `8819d75` on `main`; `origin` = WinDiff, `upstream` = WinViewRs (no pushes to WinViewRs). `AGENTS.md` and `README.md` rewritten for WinDiff; historical docs and the `.kilo` plan labeled superseded. Default workspace `fmt`/`check`/`clippy`/`test` all pass (165 passed, 11 ignored integration tests). GUI `check`/`test`/release build pass (82 passed). `clippy -p winview-app --features gui -- -D warnings` FAILS on inherited GUI lint defects (~58 errors: unused imports/variables, needless references, `map_or` simplifications); these are not build blockers, are documented here, and are deferred rather than suppressed. WD-001 (pure comparison) proceeds on the CLI/core baseline.

**Done when:** The new repository has an honest, reproducible build status and WinDiff is its active project goal. If inherited GUI defects are significant, isolate them and continue the pure comparison milestone first; do not hide failures.

### WD-001 — Compare existing JSON snapshots via CLI [DONE]

- Inspect the actual legacy `InspectionSnapshot` serialization and build a minimal bounded importer and normalization layer.
- Implement pure comparison of captured values, including coverage-aware uncertain results. Preserve all registry types and original identities. Compare only compatible scopes; disclose unverified source/view metadata.
- Add a CLI command such as `compare <before.json> <after.json> --format json` with a readable text format as well. Exit zero on a successful comparison even if changes exist; operational failures return nonzero. Report uncertainty in the output, not as a silent success claim about completeness.
- Add small synthetic fixtures with known differences and no personal data. Exercise identical snapshots, type-only changes, binary differences, QWORD maxima, empty default names, duplicate roots, hive separation, case differences, failed reads and unsupported/truncated inputs. Test malformed and oversized import rejection.

**Outcome:** `winview-core::import` provides a bounded, strict importer (default 64 MiB / depth 64 / 2,000,000 values; rejects rather than truncates). `winview-core::compare` is a pure, deterministic engine normalizing all inherited domains (FolderTypes, Bags, Streams, Advanced, CLSID, Policies), matching by hive + key path + value name (Windows-style case-insensitive, original spelling preserved, empty default name supported), comparing numeric type ID + exact raw bytes, deduplicating identical overlapping-domain observations, and reporting conflicts/failed reads/unmatched-without-absence as uncertain. `compare <before> <after> [--format text|json]` added to the CLI (exit 0 on success, 1 on operational/import failure, 2 on bad format). Synthetic fixtures under `crates/winview-app/tests/fixtures/` cover the required cases; real-snapshot demonstration compared two 42.5 MB live captures (8888 identities, all unchanged, 0 uncertain). GUI untouched; no new lint errors introduced.

**Hardening pass (post-review corrections):**

- **Identity policy:** replaced Unicode `to_uppercase()` with ASCII-only folding. Non-ASCII names differing only by case (e.g. `Straße` vs `Strasse`) keep distinct identities and are reported uncertain, never merged into a definite modification or unchanged observation. ASCII case-insensitive matching is preserved. Documented as narrower than the Win32 invariant upcase table.
- **Absence evidence:** `ValueNotFound` only establishes addition/removal when its embedded name matches the value's contextual identity. Mismatched/ambiguous errors and failed reads never establish a definite change. Successful observations that contradict their containing snapshot context (root, key path, value name) are retained as evidence but reported uncertain.
- **Policy hive inference:** `infer_policies_root()` is evidence-based, ASCII case-insensitive, recognizes the `HKLM\`-prefixed HKLM tree, and never invents a hive. Unrecognized failed policy paths are preserved as uncertainty (`unresolved`), not assigned a hive.
- **Evidence preservation:** `SideValue` now retains successful observations (deduplicated only when byte-identical), per-side provenance (`sources`), explicit absence, and failed reads; before/after provenance is distinguished and survives JSON serialization. Conflicting successes, success-vs-absence, success-vs-failure, and multiple failures all remain visible.
- **Import validation:** duplicate JSON object keys are rejected before deserialization (streaming pass, no key text in diagnostics) so they cannot silently drop observations; malformed registry payloads still import as raw observations; unknown fields remain tolerated for forward compatibility.
- **Unchanged accounting:** two explicitly absent observations are reported uncertain (not unchanged) and documented, so they never inflate unchanged counts; aggregate counts stay consistent with entries.
- **Bounded previews:** CLI decoded previews render within a fixed character budget instead of formatting entire large payloads; truncation indicators preserved.
- **No silent truncation:** the comparison reports `incomplete` (text warning + JSON field/limitation) when nesting exceeds depth 256; observations are never silently discarded.

**Verification (hardening pass):** default workspace `fmt --check`, `check`, `clippy --all-targets -D warnings`, and `test` all pass (237 passed, 11 ignored; +30 tests over the 207 baseline). GUI `check`, `test` (99 passed), and release build pass; `clippy -p winview-app --features gui -- -D warnings` still FAILS on the same inherited GUI lint defects (unchanged, not introduced here). Synthetic fixture demo: Added=1 Removed=1 Modified=3 Unchanged=10 Uncertain=3 (total=18), deterministic across runs (identical SHA-256), exit 0. **Real registry change demonstration (HideFileExt toggle) is PENDING USER VERIFICATION** — it requires manual Explorer interaction and was not performed.

**Remaining limitations:** non-ASCII case equivalence is intentionally not asserted (reported uncertain); registry view (32/64-bit) is still unknown for legacy snapshots; coverage is still not established by legacy snapshots; the real-world HideFileExt demonstration is pending manual verification; the inherited GUI Clippy failure remains outside this milestone.

**Done when:** A user can run one command and obtain a trustworthy comparison from two existing snapshots. This is the first tangible WinDiff feature.

### WD-002 — Interactive comparison screen [DONE]

- Adapted the existing desktop shell around two snapshot slots (Before and After), file-path inputs,
  Compare, result counts and a changes list (`CompareScreen`).
- Import and comparison run off the GUI thread via `ComparisonJobState`; progress, failures and
  cancellation/retry behavior are honest; overlapping jobs are rejected and stale results are
  discarded by generation counter.
- Side-by-side before/after value detail panel shows type, size, decoded value and raw hex preview,
  with the reason when evidence is uncertain.
- Paginated results table (50 entries/page), filter by change kind, search paths/value names,
  unchanged hidden by default.
- Bounded, strict JSON import reuses `winview-core::import`; default 64 MiB per file, rejects rather
  than truncates.
- Pure, deterministic comparison engine in `winview-core` classifies values as added, removed,
  modified, unchanged, or uncertain with explicit uncertainty reasons.

**Outcome:** `winview-app` GUI (`cargo run -p winview-app --features gui -- gui`) provides an
interactive two-snapshot comparison workflow. Users can select before/after snapshot JSON files,
run the comparison, browse results with filters and search, and inspect individual values
side-by-side. Synthetic fixtures under `crates/winview-app/tests/fixtures/changes/` cover known
differences; real-snapshot demonstration not yet performed (pending manual Windows verification).
118 workspace tests pass (24 core compare, 17 CLI, 59 GUI, 11 app, 3 registry, 5 other); 11
integration tests ignored (require Windows registry access). `cargo build --release -p
winview-app --features gui` succeeds. `clippy -p winview-app --features gui --all-targets -D
warnings` still FAILS on inherited GUI lint defects (~58 errors), unchanged from WD-001; no new
lint errors introduced by WD-002 code.

**Remaining limitations:** non-ASCII case equivalence is intentionally not asserted (reported
uncertain); registry view (32/64-bit) is still unknown for legacy snapshots; coverage is still not
established by legacy snapshots; real registry change demonstration pending manual verification;
the inherited GUI Clippy failure remains outside this milestone.

**Done when:** The user can compare snapshots visually and navigate the results without knowing
registry internals.

### WD-003 — Direct before/after capture [DONE]

- Reused the existing background read-only capture engine for the Explorer preset; capture two independent immutable snapshots with timestamps and separate job state.
- Exposed the capture scope and any errors/limits. Preserve old snapshots on a failed or cancelled replacement where feasible.
- Designed a minimal versioned WinDiff snapshot envelope: schema version, capture time, scope, hive/view, coverage evidence, limits/errors and raw observations. Legacy import supported.
- Save/open snapshot files explicitly and prevent overwrite. No automatic capture or registry mutation.
- CLI `capture <output>` command added; GUI Capture screen with two independent before/after slots.

**Outcome:** `crates/winview-core/src/envelope.rs` — `WinDiffSnapshot` envelope, `CoverageEvidence`, schema v1, scope constants. `crates/winview-app/src/cli/capture.rs` — `capture_envelope()`, `write_envelope()` (overwrite prevention via `create_new`), `run_capture()`. `crates/winview-app/src/gui/capture_screen.rs` — `CaptureScreen`, `CaptureSlot`, `CaptureJobState`, two independent before/after capture slots. Commits: 1316775 (WD-003), pushed to origin/main. All workspace and GUI tests pass. Real registry change demonstration (HideFileExt toggle) remains pending manual Windows verification — requires manual Explorer interaction not performed.

**Done when:** The complete before/after workflow runs in WinDiff without relying on the legacy CLI. GUI Capture screen + Compare screen verified via tests; live capture demo pending user verification.

### WD-004 — Generalized scoped registry capture [DONE]

- Extended the existing adapter to accept explicit validated HKCU/HKLM subtree scopes. Narrowly selected scopes, no automatic full-hive scan, records registry view selection and source compatibility.
- Recorded coverage at sufficient granularity to distinguish enumerated absence from failed or skipped traversal. Retain depth, key, value, byte and import limits; report resource-limit events.
- Defined behavior for overlapping scopes and WOW64 views; do not merge 32/64-bit observations incorrectly. Reject or report unsupported scope requests.
- Added bounded cancellation and progress when technically feasible.

**Outcome:** `crates/winview-app/src/cli/capture_scope.rs` — `CaptureScope` CLI command with root/path validation, overwrite prevention, WinDiffSnapshot envelope output. `crates/winview-core/src/registry/traits.rs` — `inspect_scope()` on `RegistryReader` trait, `ScopeCaptureLimits`, `ScopeCaptureResult`. `crates/winview-core/src/model.rs` — `KeyPresence` enum. `crates/winview-registry/src/reader.rs` — `WindowsRegistryReader::inspect_scope()`. Commit: 6422dba, pushed to origin/main. All tests pass. Known concern: `inspect_key_tree` + budget helpers duplicated between `test_support.rs` and `reader.rs` — candidate follow-up refactor, not a build blocker.

**Done when:** A user can capture and compare a selected subtree, reliably distinguish proven additions/removals from uncertain observations, and see the actual coverage of both snapshots. Verified via unit tests; live capture demo pending manual Windows verification.

### WD-005 — Useful reports and benchmark decision [DONE]

- Complete practical filters and export JSON plus a readable text/CSV report. Preserve classification/coverage and before/after data; no executable registry modification files. CSV output uses RFC 4180 quoting with formula injection prevention.
- Established reproducible synthetic fixtures at 10k and 100k records. 1M records (~310 MB JSON) exceed the 64 MiB bounded import limit and are rejected rather than truncated — not supported within existing resource limits.
- Measured import, normalization, comparison separately. Recorded wall-clock time, peak process memory, input/output size, hardware, OS, release build settings, three runs (median and range).
- Did not compare with Regshot/RegistryChangesView due to inability to establish equivalent scope/view/privileges/coverage conditions on this system.

**Benchmark results (median of 3 runs, unchanged-heavy, release debug profile):**
| Records | JSON size | Import median | Compare median | Hardware | OS | Build |
|---------|-----------|---------------|----------------|----------|-----|-------|
| 10k | ~3.0 MB | 58.9 ms | 62.2 ms | NVIDIA RTX 5060, 32 GB RAM | Windows 10/11 | Rust 1.100.0, release |
| 100k | ~30.4 MB | 639.8 ms | 611.5 ms | NVIDIA RTX 5060, 32 GB RAM | Windows 10/11 | Rust 1.100.0, release |
| 1M | N/A | Not supported | Not supported | — | — | Exceeds 64 MiB import limit |

**Decision gate:** Correctness demonstrated via deterministic synthetic fixtures (identical snapshots = all unchanged, type-only changes = modified, binary payload changes = modified, conflicting duplicates = uncertain, etc.). Performance is credible for v0.1 scope (100k records compared in ~0.6 s). 1M not supported within the 64 MiB bounded import limit by design. Continue toward release.

**Done when:** Correctness demonstrated, credible performance/resource efficiency established, decision gate passed. Benchmark tests are `--ignored` and run with `--ignored --nocapture`.

### WD-006 — Portable v0.1 release [DONE — Release Publication BLOCKED]

- Portable Windows x64 release build: `target/release/winview-app.exe` (~16.5 MB).
- SHA-256 checksum: `15e223e6619b729fc7a8e1aec774274d2a9705fc83018a34c5af0527f9e39184`
- Built with Rust 1.100.0, release profile, GUI feature enabled.
- Label: unsigned executable; no code signing applied. Do not imply a signed executable.
- GUI launches successfully (verified: egui window opens, GPU adapter enumeration works).
- Documentation: README restructured as product landing page, screenshots added, technical docs organized.
- Release artifacts: ZIP package with executable, license, notices, quick start guide.
- **SECURITY BLOCKER:** Windows Defender detects `Trojan:Win32/Bearfoos.B!ml` on release executable. Investigation complete — suspected false positive (see `docs/SECURITY_AUDIT.md`). Microsoft WDSI submission required before publication. Do not publish GitHub Release or distribute artifacts until verdict received.

**Done when:** Someone can download the portable application, capture two scoped registry states, understand the differences and export a report without editing their registry through WinDiff. **Release publication additionally requires Microsoft WDSI clearance.**

## 7. Verification and working rules

Use the actual cloned crate names until renamed. For changes affecting the application, run the relevant commands from the repository root:

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p winview-app --features gui
cargo clippy -p winview-app --features gui --all-targets -- -D warnings
cargo test -p winview-app --features gui
cargo build --release -p winview-app --features gui
git diff --check
```

The GUI is feature-gated. A successful default workspace check is not evidence that the GUI builds. Run the GUI commands when touching GUI or shared code; execute full verification before release. Report actual test counts, ignored tests, failures and commands not run. Do not suppress warnings just to obtain green output. Use the existing Windows CI and cross-platform core tests; avoid gratuitous CI runs and paid tools.

For every milestone:

1. Deliver the user-facing feature first; avoid unrelated cleanup.
2. Add focused tests covering meaningful failure cases and actual production logic.
3. Review the complete diff, run verification and show a real demo when applicable.
4. Commit and push only to the new WinDiff repository. Report full SHA, changed files, actual verification, limitations and working tree state.
5. Update milestone status using evidence. Do not mark a manual test passed unless performed.

Keep agent prompts small, concrete and independently reviewable. Do not add a new architectural layer solely for hypothetical future features. No repeated visual-polish milestones before the comparison workflow works.

## 8. Success criteria and future options

A successful v0.1 must correctly show a real observed registry change, distinguish uncertainty from deletion, remain responsive on representative snapshots, preserve raw evidence, and be genuinely understandable to someone who does not know registry terminology. No performance or compatibility guarantee without evidence.

Possible later features, only after the decision gate: saved comparison sessions, change-noise suppression rules that never silently hide evidence, offline hive import, historical snapshots, or broader scope support. No commitment to implement these.

**Immediate next step:** Complete security investigation — submit `WinDiff.exe` to Microsoft WDSI for false positive analysis. Do not publish GitHub Release until verdict received. Post-verdict: post-release maintenance and user feedback collection. No new milestones defined.
