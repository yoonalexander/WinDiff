# WinDiff v0.1.0 Release Notes

## Overview
WinDiff is a lightweight, read-only Windows registry comparison utility written in Rust. Capture registry snapshots before and after a software installation, configuration change, or troubleshooting session to inspect what changed — without modifying the registry.

## Download
**Portable Windows x64 executable (unsigned):**
- **Asset:** `WinDiff-v0.1.0-windows-x64.zip` (includes `WinDiff.exe`, `LICENSE.txt`, `THIRD_PARTY_NOTICES.txt`, `QUICK_START.txt`)
- **SHA-256 (ZIP):** `93e3515698d3b22983d76a0448b252edd346666776aee88d11f9fc8ac83e94b6`
- **SHA-256 (WinDiff.exe):** `15e223e6619b729fc7a8e1aec774274d2a9705fc83018a34c5af0527f9e39184`

## Requirements
- Windows 10 or Windows 11 (x64)
- No installation required — run the executable directly
- No administrator privileges required for normal use
- **Unsigned executable** — Windows SmartScreen may show a reputation warning; verify the SHA-256 checksum before running

> **Note:** This is a pre-release. Real-world registry change verification is pending. The executable is built from the `v0.1.0` tag (commit `22306f1`).

## Features

| Feature | GUI | CLI |
|---------|-----|-----|
| Read-only registry inspection | ✓ | ✓ |
| Before-and-after snapshot capture (Explorer preset) | ✓ | ✓ |
| Scoped HKCU/HKLM subtree capture | | ✓ |
| Open existing snapshot files | ✓ | ✓ |
| Deterministic value comparison | ✓ | ✓ |
| Searchable, filterable results table | ✓ | |
| Side-by-side before/after value detail | ✓ | |
| Explicit uncertainty handling | ✓ | ✓ |
| Export JSON / CSV / text reports | | ✓ |
| Portable native executable | ✓ | ✓ |

## Quick Start

### GUI
1. Download and extract `WinDiff-v0.1.0-windows-x64.zip`
2. Run `WinDiff.exe`
3. Click **Capture** → **Start Capture** (captures Explorer preset)
4. Make your system change (install software, change settings, etc.)
5. Click **Capture** → **Start Capture** on the second slot
6. Click **Compare** to see differences

### CLI
```powershell
# Capture Explorer preset
WinDiff.exe capture before.json
WinDiff.exe capture after.json

# Compare snapshots
WinDiff.exe compare before.json after.json --format text
WinDiff.exe compare before.json after.json --format json
WinDiff.exe compare before.json after.json --format csv

# Scoped capture
WinDiff.exe capture-scope --root HKCU --path "Software\MyApp" --output myscope.json
```

## Screenshots
![Comparison Results](docs/images/compare-results.png)
*Comparison results with searchable, filterable table*

![Capture Configuration](docs/images/capture-snapshots.png)
*Capture screen with two independent before/after slots*

## What's New in v0.1.0
- Initial public release of WinDiff
- Three-crate workspace: `winview-core`, `winview-registry`, `winview-app`
- Read-only registry access via `windows-rs`
- Bounded traversal with coverage evidence (prevents silent truncation)
- WinDiff snapshot envelope format (schema v1) with capture metadata
- Light theme enforced regardless of system theme
- Comprehensive test suite: 277 tests passing
- Built with Rust 1.100.0

## Known Limitations
- Captures are not atomic; concurrent background changes may appear in results
- Non-ASCII case equivalence behavior is intentionally uncertain
- Large snapshots (>64 MiB / ~1M records) are rejected rather than truncated
- No code signing; SmartScreen reputation warning expected on first run
- Windows Defender may flag heuristic false positive (Trojan:Win32/Bearfoos.B!ml) — known issue with Rust binaries

## Documentation
- [README](https://github.com/yoonalexander/WinDiff/blob/main/README.md) — Product landing page with quick start
- [Comparison Semantics](https://github.com/yoonalexander/WinDiff/blob/main/docs/comparison-semantics.md) — Detailed comparison logic
- [Benchmarks](https://github.com/yoonalexander/WinDiff/blob/main/docs/benchmarks.md) — Performance methodology and results

## Verification
All verification commands pass:
```
cargo fmt --all -- --check          PASS
cargo check --workspace             PASS
cargo clippy --workspace --all-targets -- -D warnings  PASS
cargo test --workspace              277 passed, 13 ignored
cargo test -p winview-app --features gui  137 passed, 2 ignored
```

## License
MIT License — see [LICENSE.txt](LICENSE.txt) in the release package.

## Attribution
WinDiff is an independent continuation of the WinViewRs project, inspired by [WinSetView](https://github.com/LesFerch/WinSetView) by Les Ferch. Original copyright and license notices preserved.