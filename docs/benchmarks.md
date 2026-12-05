# Benchmarks

## Methodology

- **Workload**: Synthetic fixtures with identical before/after snapshots (unchanged-heavy)
- **Records**: 10,000 and 100,000 registry values per snapshot
- **Runs**: 3 runs per configuration, median reported
- **Build**: Rust 1.100.0, release profile (`--release`), `winview-app` with `gui` feature
- **Hardware**: NVIDIA RTX 5060, 32 GB RAM
- **OS**: Windows 11 (build 22631+)
- **Measurement**: Wall-clock time via `std::time::Instant`
- **Import**: `import_winview_snapshot` (one snapshot)
- **Comparison**: `compare` engine (two snapshots)

## Results

| Records | JSON size (per snapshot) | Import median | Compare median |
|---------|--------------------------|---------------|----------------|
| 10,000  | ~3.0 MB                  | 58.9 ms       | 62.2 ms        |
| 100,000 | ~30.4 MB                 | 639.8 ms      | 611.5 ms       |
| 1,000,000 | Not supported          | —             | —              |

### 1M Record Limitation

The 1M record fixture (~310 MB JSON per snapshot) exceeds the default 64 MiB bounded import limit (`DEFAULT_IMPORT_LIMITS.max_bytes`). The importer rejects oversized input rather than truncating it. This is by design to prevent unbounded memory usage.

To compare larger snapshots, increase the import limit programmatically or split captures into smaller scopes.

## Running Benchmarks

Benchmarks are implemented as ignored tests in `crates/winview-app/src/cli/compare.rs`:

```powershell
# Run 10k benchmark
cargo test -p winview-app --features gui -- benchmark_import_and_compare_10k --ignored --nocapture

# Run 100k benchmark
cargo test -p winview-app --features gui -- benchmark_import_and_compare_100k --ignored --nocapture
```

## Notes

- Results are hardware-dependent; no competitor benchmarks (Regshot, RegistryChangesView) have been established
- Equivalent scope/view/privileges/coverage conditions could not be verified on this system
- Import time includes JSON parsing, validation, and normalization
- Comparison time includes identity matching, deduplication, and classification
- Both operations are single-threaded; no parallelization is currently used
- Memory usage scales roughly linearly with record count (not formally measured)

## Resource Limits

Default capture limits (enforced during live registry capture):

| Limit | Default |
|-------|---------|
| Max keys per scope | 50,000 |
| Max values per key | 1,000 |
| Max value bytes | 1 MiB |
| Max snapshot bytes | 50 MiB |
| Max recursion depth | 32 |

Default import limits (enforced during JSON import):

| Limit | Default |
|-------|---------|
| Max input bytes | 64 MiB |
| Max nesting depth | 64 |
| Max values | 2,000,000 |

Snapshots hitting limits are marked `Partial` with `CoverageEvidence` recording limit events.