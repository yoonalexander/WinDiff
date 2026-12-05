# Changelog

All notable changes to WinDiff are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-05

### Added
- Initial WinDiff release: portable Windows x64 executable for registry snapshot comparison
- Read-only registry inspection via GUI and CLI
- Before-and-after snapshot capture with Explorer preset (captures HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer and HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer)
- Scoped HKCU/HKLM subtree capture via CLI (`capture-scope` command)
- Open and compare existing WinDiff snapshot files (.json)
- Deterministic value comparison with explicit uncertainty handling (unchanged, modified, added, removed, uncertain)
- Searchable, filterable results table in GUI
- Side-by-side before/after value detail inspection in GUI
- Export comparison reports as JSON, CSV, or text (CLI)
- Light theme enforced regardless of system theme (white background, blue accents)
- WinDiff snapshot envelope format (schema v1) with capture metadata, coverage evidence, and bounded traversal limits

### Technical Details
- Built with Rust 1.100.0, release profile, `gui` feature enabled
- Three-crate workspace: `winview-core`, `winview-registry`, `winview-app`
- Uses `eframe`/`egui` for GUI, `windows-rs` for registry access
- Bounded traversal with coverage evidence prevents silent truncation
- All registry access is read-only; no writes, deletions, or modifications
- Unsigned executable; Windows Defender may flag heuristic false positive (Trojan:Win32/Bearfoos.B!ml)

### Verification
- `cargo fmt --all -- --check`: PASS
- `cargo check --workspace`: PASS
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS
- `cargo test --workspace`: 277 passed, 13 ignored
- `cargo test -p winview-app --features gui`: 137 passed (116 lib + 21 integration), 2 ignored

### Known Limitations
- Captures are not atomic; concurrent background changes may appear in results
- Non-ASCII case equivalence behavior is intentionally uncertain
- 1M+ record snapshots rejected (exceeds 64 MiB bounded import limit)
- GUI clippy lints (~58 pre-existing) deferred, not suppressed
- No code signing; SmartScreen reputation warning expected on first run

### Documentation
- README restructured as product landing page with download section, screenshots, features table, quick start
- `docs/comparison-semantics.md`: Detailed comparison logic and uncertainty handling
- `docs/benchmarks.md`: Benchmark methodology and results
- `docs/images/`: Authentic application screenshots (compare-results, comparison-detail, capture-snapshots)

### SHA-256
- `winview-app.exe`: `15e223e6619b729fc7a8e1aec774274d2a9705fc83018a34c5af0527f9e39184`