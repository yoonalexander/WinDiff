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

### Implemented (WinDiff)

- `compare` CLI command that diffs two existing `InspectionSnapshot` JSON files (WD-001).
- Bounded, strict JSON importer that preserves raw type IDs, bytes, identities, and provenance.
- Pure, deterministic comparison engine in `winview-core` classifying values as added, removed,
  modified, unchanged, or uncertain, with explicit uncertainty reasons.
- Text and JSON comparison output; exit code 0 on a successful comparison even when differences or
  uncertain observations exist.
- Interactive comparison GUI (WD-002): two snapshot file selectors, comparison job state with
  cancellation/retry and stale-result rejection, classification summary counts, filterable and
  searchable paginated results table, and side-by-side before/after value detail panel with hex and
  decoded previews.

### Planned (not yet implemented)

- Direct before/after capture and generalized scoped capture (WD-003, WD-004).
- Portable v0.1 release and reproducible benchmarks (WD-005, WD-006).

The inherited registry capture engine and the new comparison engine both exist. No performance
advantage is claimed without benchmark evidence.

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

# Compare two existing snapshots (text by default)
cargo run -p winview-app -- compare before.json after.json

# Machine-readable comparison
cargo run -p winview-app -- compare before.json after.json --format json

# Launch the native GUI (feature-gated)
cargo run -p winview-app --features gui -- gui
```

JSON is the preferred machine-readable inspection format.

## Comparing snapshots

`compare` loads two existing `InspectionSnapshot` JSON files (for example produced by
`dump --format json`), matches physical registry values by hive, key path, and value name, and
reports added, removed, modified, unchanged, and uncertain observations.

```powershell
cargo run -p winview-app -- compare before.json after.json
cargo run -p winview-app -- compare before.json after.json --format json
```

Behavior and limitations:

- Comparison uses the numeric registry type ID and exact raw bytes; decoded text is explanatory only.
- Names are matched **ASCII case-insensitively**, which is exact for the ASCII range. Non-ASCII names
  that differ only by case (for example `Straße` vs `Strasse`, or `Ä` vs `ä`) keep **distinct**
  identities and are reported as uncertain rather than merged; original spelling is preserved for
  display. This is deliberately narrower than the Win32 invariant upcase table, which cannot be
  reproduced faithfully in a platform-neutral crate.
- HKCU and HKLM observations are kept separate; the empty value name is the valid default value.
- A value is only added/removed when absence is **explicitly evidenced** by a `ValueNotFound` read
  whose embedded name matches the value's identity. A mismatched or ambiguous `ValueNotFound`, or a
  failed read, never establishes addition or removal.
- Observations that contradict their containing snapshot context (wrong hive, key path, or value
  name) are preserved as evidence but reported as **uncertain**, never as a definite change.
- Conflicting duplicate observations from overlapping snapshot domains are reported as uncertain, and
  the provenance (observation sources) of every successful observation is retained per side.
- Two explicitly absent observations (absent in both snapshots) are reported as **uncertain**, not as
  unchanged, so they never inflate the unchanged-value count.
- Legacy snapshots do not record the registry view (32/64-bit) and do not establish complete
  coverage. Unmatched values are reported as **uncertain** rather than added/removed unless absence
  is explicitly evidenced.
- Capture timestamps and metadata differences are never reported as registry changes.
- Input is bounded (default 64 MiB per file) and rejected rather than truncated when malformed,
  unsupported, oversized, or structurally excessive. Duplicate JSON object keys are rejected so they
  cannot silently drop a captured observation; malformed registry *payloads* remain valid raw
  observations when the containing snapshot is structurally valid.
- If observations are nested beyond the supported depth (256) the report is explicitly marked
  **incomplete** in both text and JSON output; observations are never silently discarded.

## CLI exit codes

| Code | Meaning |
|---|---|
| 0 | Complete inspection, successful comparison, or successful help/version command |
| 1 | Failed inspection, comparison operational error (e.g. unreadable/invalid snapshot) |
| 2 | Invalid command, arguments, or unsupported output format |
| 3 | Partial inspection |

A `compare` that completes successfully returns 0 even when differences or uncertain observations
exist. Partial and Failed snapshots are still emitted when output succeeds. Serialization and I/O
failures take precedence over inspection status. Tracing output is written to stderr.

## Architecture

WinDiff is organized as a three-crate Rust workspace (internal crate names retained temporarily):

- **winview-core**: Platform-neutral models, registry traits, shared inspection utilities, version
  capabilities, and test support.
- **winview-registry**: Windows registry access, native enumeration, decoding, inspection, and version
  detection.
- **winview-app**: CLI commands, output formatting, profile model, and feature-gated GUI.

```text
                   App Layer (winview-app)
           CLI: inspect / dump / export / compare / gui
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

See [ROADMAP.md](ROADMAP.md). WD-000 (pivot baseline), WD-001 (compare two existing JSON snapshots
through the CLI), and WD-002 (interactive comparison GUI) are complete. No dates are promised.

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