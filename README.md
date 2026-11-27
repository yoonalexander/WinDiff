# WinDiff

A native Rust desktop utility for capturing, comparing, and analyzing Windows registry changes.

WinDiff answers one question: **What changed in my Windows registry between two points in time?**

```text
Capture before → Make a change outside WinDiff → Capture after → Compare → Inspect/export differences
```

Existing snapshots can also be opened and compared without accessing the live registry.

## Intended use cases

- Investigating changes made by software installations.
- Understanding the effects of Windows settings changes.
- Comparing registry states during debugging.
- Inspecting before-and-after configuration differences.

## Project status

WinDiff is an independent continuation of the WinViewRs project, pivoting from a WinSetView
reimplementation toward a registry snapshot comparison utility. See [ROADMAP.md](ROADMAP.md) for the
authoritative plan and milestone definitions.

### Implemented (inherited from WinViewRs)

- Read-only Windows registry capture engine with bounded traversal and resource limits.
- Typed registry models, value decoding, and structured snapshots (`InspectionSnapshot`).
- CLI inspection commands (`inspect`, `dump`, `export`) with human-readable, JSON, and TOML output.
- A feature-gated native egui/eframe desktop inspector for browsing captured snapshots.

### Planned (not yet implemented)

- The comparison engine that diffs two snapshots (added, removed, modified, uncertain).
- A `compare` CLI command and two-snapshot before/after workflow.
- An interactive comparison screen.
- Direct before/after capture and generalized scoped capture.
- Portable v0.1 release and reproducible benchmarks.

The inherited registry capture engine exists, but the comparison engine has **not** been implemented
yet. No performance advantage is claimed without benchmark evidence.

## Requirements

- Windows 10 or Windows 11 as intended application targets.
- Rust 1.100.0, pinned by `rust-toolchain.toml`.
- Standard Windows Rust/MSVC build prerequisites.
- No administrator privileges required for normal inspection.

Not all Windows versions or builds have been tested.

The `winview-core` crate is platform-neutral and tested on Linux, macOS, and Windows. The complete
application is Windows-specific.

## Getting started

```powershell
git clone https://github.com/yoonalexander/WinDiff.git
cd WinDiff

cargo build --workspace

cargo run -p winview-app -- --help

cargo run -p winview-app -- inspect

cargo run -p winview-app -- dump --format json

cargo run -p winview-app -- export

# Launch the native GUI (feature-gated)
cargo run -p winview-app --features gui -- gui
```

JSON is the preferred machine-readable inspection format.

## CLI exit codes

| Code | Meaning |
|---|---|
| 0 | Complete inspection, or successful help/version command |
| 1 | Failed inspection or operational error |
| 2 | Invalid command, arguments, or unsupported output format |
| 3 | Partial inspection |

Partial and Failed snapshots are still emitted when output succeeds. Serialization and I/O failures
take precedence over inspection status. Tracing output is written to stderr.

## Architecture

WinDiff is organized as a three-crate Rust workspace (internal crate names retained temporarily):

- **winview-core**: Platform-neutral models, registry traits, shared inspection utilities, version
  capabilities, and test support.
- **winview-registry**: Windows registry access, native enumeration, decoding, inspection, and version
  detection.
- **winview-app**: CLI commands, output formatting, profile model, and feature-gated GUI.

```text
                   App Layer (winview-app)
           CLI: inspect / dump / export / gui
           GUI: egui/eframe (feature-gated)
                     |
                     v
           Core Layer (winview-core)
    InspectionSnapshot, RegistryValue, traits,
    shared error-counting utilities, version model
                     |
                     v
         Platform Layer (winview-registry)
    WindowsRegistryReader, native Win32 enumeration,
    RtlGetVersion detection, decoding, resource limits
```

`winview-core` builds on all platforms; `winview-registry` and `winview-app` are Windows-specific.

## Safety

- All registry access is read-only. No registry writes or deletions.
- No Explorer restarts. No automatic elevation.
- No apply, restore, or reset functionality.
- Captures are not atomic; WinDiff compares observed state, not a complete event history.

Registry snapshots may contain personal paths and other system-specific data. Never commit real
snapshots; inspect and redact them before sharing.

## Development

```powershell
cargo check --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

GUI-feature variants (run when touching GUI or shared code):

```powershell
cargo check -p winview-app --features gui
cargo clippy -p winview-app --features gui --all-targets -- -D warnings
cargo test -p winview-app --features gui
cargo build --release -p winview-app --features gui
```

## Roadmap

See [ROADMAP.md](ROADMAP.md). The immediate next milestone is WD-001: compare two existing JSON
snapshots through the CLI. No dates are promised.

Historical WinViewRs development records are preserved under `docs/` and are superseded by
`ROADMAP.md`.

## Attribution and license

WinDiff builds upon [WinViewRs](https://github.com/yoonalexander/WinViewRs), which originated as an
independent Rust implementation inspired by [WinSetView](https://github.com/LesFerch/WinSetView) by
Les Ferch.

WinSetView is by Les Ferch and is licensed under the MIT License.

WinDiff is an independent project, not an official WinSetView release, and is not affiliated with or
endorsed by the original author.

WinDiff is released under the MIT License. See [LICENSE](LICENSE). The original copyright and license
notices are preserved, and Les Ferch is clearly attributed for reused or adapted material.