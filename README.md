# WinDiff

WinDiff is a lightweight, read-only Windows registry comparison utility written in Rust. Capture registry snapshots before and after a software installation, configuration change, or troubleshooting session to inspect what changed.

WinDiff compares observed registry values at two points in time without modifying the registry.

![WinDiff comparison results](docs/images/compare-results.png)

## Download

**Portable Windows x64 executable (unsigned):**

- [WinDiff v0.1.0 Release](https://github.com/yoonalexander/WinDiff/releases/tag/v0.1.0)
- Direct asset: `WinDiff-v0.1.0-windows-x64.zip` (includes `WinDiff.exe`, `LICENSE.txt`, `THIRD_PARTY_NOTICES.txt`, `QUICK_START.txt`)
- SHA-256: `15e223e6619b729fc7a8e1aec774274d2a9705fc83018a34c5af0527f9e39184`

**Requirements:**

- Windows 10 or Windows 11 (x64)
- No installation required — run the executable directly
- No administrator privileges required for normal use
- Unsigned executable — Windows SmartScreen may show a reputation warning; verify the SHA-256 checksum before running

> **Note:** This is a pre-release. Real-world registry change verification is pending. The executable is built from the `v0.1.0` tag (commit `22306f1`).

## Why WinDiff?

- Investigate configuration changes made by software installations or system updates
- Understand registry modifications from Windows settings changes
- Compare system states during debugging or troubleshooting
- Inspect before-and-after differences without editing the registry
- Review raw registry value evidence with byte-accurate comparison

WinDiff captures observed registry state at two points in time. It does not record a complete history of registry events, and concurrent background changes may appear in results.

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

### Uncertainty Handling

When a registry value cannot be read or snapshot coverage is incomplete, WinDiff avoids automatically treating missing evidence as a confirmed deletion. Such observations are classified as **Uncertain** with a specific reason (e.g., read failure, incomplete coverage, conflicting duplicates, non-ASCII case ambiguity).

## Quick Start (Graphical)

1. **Launch WinDiff** — Run `WinDiff.exe` (double-click or from terminal)
2. **Choose Capture Snapshots** — Select the "Capture snapshots" navigation item
3. **Capture Before** — Enter a destination path (e.g., `C:\Users\Name\Documents\before.json`) and click **Capture**
4. **Make Your Change** — Perform the software installation, settings change, or configuration update outside WinDiff
5. **Capture After** — Enter a destination path (e.g., `C:\Users\Name\Documents\after.json`) and click **Capture** on the After slot
6. **Compare** — Switch to "Compare snapshots", enter the two file paths, click **Compare**
7. **Inspect** — Browse the results table, filter by classification, search paths/values, click a row to see side-by-side before/after detail
8. **Export** — Use the CLI for machine-readable reports (JSON, CSV, text)

The application opens to the **Compare snapshots** screen by default. Use the left sidebar (or top navigation on narrow windows) to switch between **Compare snapshots**, **Capture snapshots**, and other tools.

## Understanding Comparison Results

| Classification | Meaning |
| --- | --- |
| **Added** | Evidence establishes that a value exists after the change but was absent before. |
| **Removed** | Evidence establishes that a previously existing value is absent afterward. |
| **Modified** | The registry type or raw value bytes changed. |
| **Unchanged** | The compared registry value is equivalent. |
| **Uncertain** | Available observations do not establish a definite comparison result. |

**Reasons for Uncertain classification:**
- Read failures (access denied, key/value not found, other errors)
- Incomplete snapshot coverage (resource limits hit during capture)
- Conflicting duplicate observations from overlapping domains
- Non-ASCII names differing only by case (e.g., `Straße` vs `Strasse`)
- Legacy snapshots lacking registry view (32/64-bit) or complete coverage metadata
- Observations contradicting their snapshot context

[Detailed comparison semantics](docs/comparison-semantics.md)

## Performance

Synthetic benchmark results (median of 3 runs, unchanged-heavy workload, release build, Rust 1.100.0, Windows 11, 32 GB RAM):

| Records | JSON size (per snapshot) | Import (median) | Comparison (median) |
|---------|--------------------------|-----------------|---------------------|
| 10,000  | ~3.0 MB                  | 58.9 ms         | 62.2 ms             |
| 100,000 | ~30.4 MB                 | 639.8 ms        | 611.5 ms            |
| 1,000,000 | Not supported          | —               | —                   |

- Import measures one snapshot; comparison measures the diff of two snapshots
- 1M records (~310 MB JSON) exceeds the default 64 MiB bounded import limit and is rejected
- Results are hardware-dependent; no competitor benchmarks have been established
- [Benchmark methodology and raw data](docs/benchmarks.md)

## Why Rust?

- Native Windows API integration via the `windows` crate
- Memory-safe parsing and comparison logic for untrusted registry data
- Strongly typed registry models prevent confusion between raw bytes and decoded values
- Predictable ownership of large snapshot structures without garbage collection pauses
- Efficient processing of registry observations (100k records compared in ~0.6 s)
- Distribution as a single native executable with no runtime dependencies
- Clean separation of platform-neutral comparison logic (`winview-core`) from Windows-specific registry access (`winview-registry`)

Rust does not automatically make WinDiff faster, smaller, or safer than every competing implementation. Safety and performance depend on correct implementation.

## Architecture

Three-crate workspace (internal crate names retained temporarily):

- **winview-core** — Platform-neutral models, comparison engine, import/validation, shared traits
- **winview-registry** — Windows registry access, native enumeration, decoding, bounded traversal
- **winview-app** — CLI commands, output formatting, egui/eframe desktop GUI (feature-gated)

```
                    App Layer (winview-app)
            CLI: inspect / dump / export / compare / capture / capture-scope / gui
            GUI: egui/eframe — Compare / Capture / Registry browsers
                      |
                      v
            Core Layer (winview-core)
     InspectionSnapshot, RegistryValue, traits,
     comparison engine, import/validation, version model
                      |
                      v
          Platform Layer (winview-registry)
     WindowsRegistryReader, Win32 enumeration,
     RtlGetVersion detection, decoding, resource limits
```

`winview-core` builds on all platforms; `winview-registry` and `winview-app` are Windows-specific.

## Privacy and Safety

- **Read-only registry access** — No registry writes or deletions
- **No automatic elevation** — Runs with standard user privileges
- **No Explorer restarts** — No system disruption
- **No restore/reset functionality** — Snapshots are not restorable backups
- **Explicit overwrite prevention** — Capture and export never overwrite existing files
- **Captures are not atomic** — Compare observed state, not a complete event history
- **Bounded resource use** — Capture, import, comparison, and UI limits prevent unbounded memory growth
- **Sensitive data in snapshots** — Registry captures may contain personal paths, tokens, identifiers; never share real snapshots publicly without review

## Known Limitations

- **Unsigned executable** — Windows SmartScreen reputation warnings are expected
- **Bounded snapshot import** — Default 64 MiB per file; larger snapshots rejected
- **Bounded registry capture** — Default limits: 50k keys, 1k values/key, 1 MiB/value, 50 MiB/snapshot, depth 32
- **Conservative non-ASCII handling** — Case differences outside ASCII reported as Uncertain
- **Legacy snapshot limitations** — No registry view metadata, no complete coverage evidence
- **Real-world verification pending** — HideFileExt toggle demonstration not yet performed
- **No established competitor performance advantage** — Regshot/RegistryChangesView benchmarks not run
- **Windows 10/11 x64 only** — Other versions/architectures untested
- **Inherited GUI clippy lints** — ~58 pre-existing warnings in GUI code (not build blockers)

These are design constraints for a v0.1 scope, not defects.

## Command-Line Usage

```powershell
# Show help
.\WinDiff.exe --help

# Compare two snapshots (text output)
.\WinDiff.exe compare before.json after.json

# Machine-readable JSON comparison
.\WinDiff.exe compare before.json after.json --format json

# CSV export with RFC 4180 quoting and formula injection prevention
.\WinDiff.exe compare before.json after.json --format csv

# Capture Explorer preset snapshot
.\WinDiff.exe capture C:\path\to\snapshot.json

# Capture scoped HKCU/HKLM subtree
.\WinDiff.exe capture-scope HKCU "Software\MyApp" C:\path\to\snapshot.json

# Launch GUI
.\WinDiff.exe gui
```

**Exit codes:** 0 = success (even with differences), 1 = operational failure, 2 = invalid arguments, 3 = partial capture.

## Build from Source

**Prerequisites:**
- Windows 10/11 with Visual Studio Build Tools (MSVC)
- Rust 1.100.0 (pinned via `rust-toolchain.toml`)

```powershell
git clone https://github.com/yoonalexander/WinDiff.git
cd WinDiff

# Build CLI only
cargo build --workspace --release --locked

# Build with GUI (feature-gated)
cargo build --release -p winview-app --features gui --locked

# Executable at: target/release/winview-app.exe
# Rename to WinDiff.exe for distribution if desired
```

## License and Attribution

WinDiff is released under the **MIT License**. See [LICENSE](LICENSE).

WinDiff builds upon [WinViewRs](https://github.com/yoonalexander/WinViewRs), which originated as an independent Rust implementation inspired by [WinSetView](https://github.com/LesFerch/WinSetView) by **Les Ferch** (MIT License).

WinDiff is an independent project, not an official WinSetView release, and is not affiliated with or endorsed by the original author. Original copyright and license notices are preserved.