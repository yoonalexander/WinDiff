# Comparison Semantics

This document describes the detailed comparison logic used by WinDiff. For a high-level overview, see the [README](README.md#understanding-comparison-results).

## Identity Matching

Registry values are matched by four-tuple identity:

1. **Hive** — HKCU or HKLM (kept separate)
2. **Registry view** — 32-bit or 64-bit (when known; legacy snapshots lack this)
3. **Key path** — Full registry key path, ASCII case-insensitive
4. **Value name** — Value name within the key, ASCII case-insensitive; empty name = default value

### ASCII Case-Insensitive Matching

- ASCII letters A-Z/a-z are folded to uppercase for comparison
- Non-ASCII characters (e.g., `Straße` vs `Strasse`, `Ä` vs `ä`) are **not** folded
- Non-ASCII names differing only by case keep **distinct identities** and are reported as **Uncertain**
- Original spelling is preserved for display

This is narrower than the Win32 invariant upcase table (LCMapString with LCMAP_UPPERCASE), which cannot be faithfully reproduced in the platform-neutral `winview-core` crate.

## Value Comparison

Comparison uses the **numeric registry type ID** and **exact raw bytes**. Decoded text is explanatory only.

| Type ID | Name | Comparison |
|---------|------|------------|
| 1 | REG_SZ | Exact byte comparison (UTF-16LE) |
| 2 | REG_EXPAND_SZ | Exact byte comparison |
| 3 | REG_BINARY | Exact byte comparison |
| 4 | REG_DWORD | Exact 4-byte little-endian comparison |
| 7 | REG_MULTI_SZ | Exact byte comparison (double-null terminated) |
| 11 | REG_QWORD | Exact 8-byte little-endian comparison |
| 0 | REG_NONE | Exact byte comparison |
| Other | REG_OTHER(n) | Exact byte comparison |

**No normalization** is applied to decoded values. A `REG_DWORD` with value `1` stored as `01 00 00 00` differs from `00 00 00 01` (endianness mismatch).

## Change Classification

| Classification | Required Evidence |
|----------------|-------------------|
| **Added** | After value observed successfully; before absence established by explicit `ValueNotFound` in a comparable, covered scope |
| **Removed** | Before value observed successfully; after absence established by explicit `ValueNotFound` in a comparable, covered scope |
| **Modified** | Successful observations on both sides with differing type ID or raw bytes |
| **Unchanged** | Successful observations on both sides with identical type ID and raw bytes |
| **Uncertain** | Missing evidence, failed reads, incomplete coverage, incompatible views/scopes, or conflicting observations |

### Absence Evidence

A value is only classified as Added/Removed when absence is **explicitly evidenced** by a `ValueNotFound` read error whose embedded name matches the value's contextual identity.

- Mismatched or ambiguous `ValueNotFound` → never establishes addition/removal
- Failed read (access denied, other errors) → never establishes addition/removal
- Successful observation contradicting its snapshot context (wrong hive, key path, or value name) → preserved as evidence but reported Uncertain

## Coverage and Uncertainty

### Legacy Snapshots

Legacy `InspectionSnapshot` JSON files (from WinViewRs) do not record:
- Registry view (32/64-bit)
- Complete per-scope coverage evidence
- Capture limits or limit events

Therefore, unmatched values in legacy snapshots are reported as **Uncertain** rather than Added/Removed unless absence is explicitly evidenced by `ValueNotFound`.

### WinDiff Snapshots

WinDiff snapshot envelopes (schema v1) include:
- `CoverageEvidence` with limit events (depth, key count, value count, value size, snapshot size)
- Registry view when available
- Explicit `has_successful_observations` flag

This enables more reliable Added/Removed classifications for new captures.

### Conflicting Duplicates

When the same physical registry record is observed multiple times from overlapping capture domains (e.g., FolderTypes + Bags):

- **Byte-identical observations** → deduplicated, provenance merged
- **Conflicting observations** (different bytes/type) → reported as **Uncertain**, all observations retained with per-side provenance

### Depth Limit

Observations nested beyond depth 256 are marked `incomplete` in the report (text warning + JSON field). Observations are never silently discarded.

## Provenance

Every successful observation retains its `ObservationSource` (e.g., `HkcuFolderTypes`, `HkcuBags`, `HkcuAdvanced`, `HklmPolicies`, etc.). Per-side provenance survives JSON serialization and is visible in:

- CLI text output (`source: HKCU Bags`)
- CLI JSON output (`"source": "HkcuBags"`)
- CLI CSV output (`source` column)
- GUI detail panel

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Successful comparison (even with differences/uncertain observations) |
| 1 | Operational failure (unreadable/invalid snapshot, import error) |
| 2 | Invalid command, arguments, or unsupported format |
| 3 | Partial inspection (not applicable to compare) |

## Output Formats

### Text (default)
Human-readable summary with counts and detailed entries for non-Unchanged classifications.

### JSON
Machine-readable `ComparisonReport` with all entries, counts, metadata, and limitations.

### CSV
RFC 4180 compliant with:
- Formula injection prevention (tab prefix for fields starting with `=`, `+`, `-`, `@`, tab)
- Proper quoting for commas, quotes, newlines
- Bounded decoded previews (120 chars max)
- One row per comparison entry