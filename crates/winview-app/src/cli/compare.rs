// winview-app/src/cli/compare.rs

use anyhow::{bail, Context, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

use winview_core::compare::{compare, Classification, ComparisonReport, SideValue};
use winview_core::import::{import_winview_snapshot, DEFAULT_IMPORT_LIMITS};
use winview_core::model::RawRegistryValue;

/// Maximum number of raw bytes shown in a text preview before truncation.
const HEX_PREVIEW_BYTES: usize = 32;
/// Maximum decoded text characters shown in a text preview.
const DECODED_PREVIEW_CHARS: usize = 120;

/// `compare <before.json> <after.json> [--format text|json|csv]`
pub fn run_compare(before: &Path, after: &Path, format: &str) -> Result<ExitCode> {
    if format != "text" && format != "json" && format != "csv" {
        eprintln!("Unsupported format: {format}");
        return Ok(ExitCode::from(2));
    }

    let before_bytes = read_bounded(before, DEFAULT_IMPORT_LIMITS.max_bytes)?;
    let after_bytes = read_bounded(after, DEFAULT_IMPORT_LIMITS.max_bytes)?;

    let before_snapshot = import_winview_snapshot(&before_bytes)
        .with_context(|| format!("failed to import before snapshot {}", before.display()))?
        .snapshot;
    let after_snapshot = import_winview_snapshot(&after_bytes)
        .with_context(|| format!("failed to import after snapshot {}", after.display()))?
        .snapshot;

    let report = compare(&before_snapshot, &after_snapshot);

    let stdout = std::io::stdout();
    let mut writer = stdout.lock();

    match format {
        "json" => write_json(&report, &mut writer)?,
        "csv" => write_csv(&report, &mut writer)?,
        _ => write_text(&report, &mut writer)?,
    }

    // A successful comparison exits zero even when changes or uncertain
    // observations exist. Operational failures above return nonzero.
    Ok(ExitCode::SUCCESS)
}

/// Read a file enforcing the byte limit while reading, not via metadata.
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file =
        File::open(path).with_context(|| format!("failed to open snapshot {}", path.display()))?;
    let mut reader = file.take(limit.saturating_add(1));
    let mut buffer = Vec::new();
    reader
        .read_to_end(&mut buffer)
        .with_context(|| format!("failed to read snapshot {}", path.display()))?;
    if buffer.len() as u64 > limit {
        bail!(
            "snapshot {} exceeds the maximum import size of {limit} bytes",
            path.display()
        );
    }
    Ok(buffer)
}

fn write_json(report: &ComparisonReport<'_>, writer: &mut impl Write) -> Result<()> {
    serde_json::to_writer_pretty(&mut *writer, report)?;
    writeln!(writer)?;
    writer.flush()?;
    Ok(())
}

/// Write the comparison report as CSV with one row per entry.
///
/// CSV fields are RFC 4180 quoted when they contain a comma, double-quote,
/// newline, or carriage return. Fields that begin with a formula-triggering
/// character (=, +, -, @, or tab) are prefixed with a tab to prevent CSV
/// formula injection in spreadsheet applications.
fn write_csv(report: &ComparisonReport<'_>, writer: &mut impl Write) -> Result<()> {
    writeln!(
        writer,
        "classification,root,key_path,value_name,before_type,before_raw_bytes,before_decoded,before_absent,before_failures,after_type,after_raw_bytes,after_decoded,after_absent,after_failures,reason"
    )?;

    for entry in &report.entries {
        let before = &entry.before;
        let after = &entry.after;

        let before_obs = render_observations_csv(before);
        let after_obs = render_observations_csv(after);
        let before_decoded = before
            .observations
            .first()
            .map(|o| decoded_preview_for_csv(o.decoded.as_ref()))
            .unwrap_or_default();
        let after_decoded = after
            .observations
            .first()
            .map(|o| decoded_preview_for_csv(o.decoded.as_ref()))
            .unwrap_or_default();

        writeln!(
            writer,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_field(format!("{:?}", entry.classification)),
            csv_field(hive_label(entry.identity.root).to_string()),
            csv_field(entry.key_path.clone()),
            csv_field(entry.value_name.clone()),
            csv_field(before_obs.0),
            csv_field(before_obs.1),
            csv_field(before_decoded),
            csv_field(before.absent.to_string()),
            csv_field(render_failures_csv(before)),
            csv_field(after_obs.0),
            csv_field(after_obs.1),
            csv_field(after_decoded),
            csv_field(after.absent.to_string()),
            csv_field(render_failures_csv(after)),
            csv_field(entry.reason.clone().unwrap_or_default()),
        )?;
    }

    writer.flush()?;
    Ok(())
}

/// Render successful observations as `(type_name, hex_bytes)` for CSV.
fn render_observations_csv(side: &SideValue<'_>) -> (String, String) {
    match side.observations.len() {
        0 => (String::new(), String::new()),
        1 => {
            let raw = &side.observations[0];
            (type_name(raw.raw_type_id), hex_preview(&raw.raw_bytes))
        }
        _ => {
            let types: Vec<String> = side
                .observations
                .iter()
                .map(|o| type_name(o.raw_type_id))
                .collect();
            let hexes: Vec<String> = side
                .observations
                .iter()
                .map(|o| hex_preview(&o.raw_bytes))
                .collect();
            (
                format!("CONFLICTING ({})", types.join("; ")),
                format!("CONFLICTING ({})", hexes.join("; ")),
            )
        }
    }
}

/// Render read failures for CSV.
fn render_failures_csv(side: &SideValue<'_>) -> String {
    if side.failures.is_empty() {
        return String::new();
    }
    let msgs: Vec<String> = side.failures.iter().map(|f| format!("{f:?}")).collect();
    msgs.join("; ")
}

/// Bounded decoded preview for CSV (no multi-line formatting).
fn decoded_preview_for_csv(decoded: Option<&winview_core::RegistryValue>) -> String {
    match decoded {
        Some(winview_core::RegistryValue::String(text))
        | Some(winview_core::RegistryValue::ExpandString(text)) => {
            let mut out = String::new();
            let mut remaining = 120;
            let truncated = push_bounded(&mut out, &mut remaining, text);
            if truncated {
                out.push_str("... (truncated)");
            }
            out
        }
        Some(winview_core::RegistryValue::Dword(n)) => n.to_string(),
        Some(winview_core::RegistryValue::Qword(n)) => n.to_string(),
        Some(winview_core::RegistryValue::Binary(bytes)) => {
            let mut out = String::new();
            let mut remaining = 120;
            out.push('[');
            for (i, b) in bytes.iter().enumerate() {
                if remaining == 0 {
                    break;
                }
                if i > 0 {
                    let _ = push_bounded(&mut out, &mut remaining, ", ");
                }
                let _ = push_bounded(&mut out, &mut remaining, &b.to_string());
            }
            if bytes.len() > 120 {
                out.push_str("... (truncated)");
            } else {
                out.push(']');
            }
            out
        }
        Some(winview_core::RegistryValue::MultiString(parts)) => {
            let mut out = String::new();
            let mut remaining = 120;
            out.push('[');
            for (i, p) in parts.iter().enumerate() {
                if remaining == 0 {
                    break;
                }
                if i > 0 {
                    let _ = push_bounded(&mut out, &mut remaining, ", ");
                }
                let _ = push_bounded(&mut out, &mut remaining, p);
            }
            if parts.len() > 120 {
                out.push_str("... (truncated)");
            } else {
                out.push(']');
            }
            out
        }
        None => String::new(),
    }
}

/// Escape a CSV field per RFC 4180, with CSV formula injection prevention.
fn csv_field(value: String) -> String {
    // CSV formula injection: fields starting with =, +, -, @, or tab are
    // prefixed with a tab so spreadsheet apps treat them as literal text.
    let needs_formula_guard = matches!(value.chars().next(), Some('=' | '+' | '-' | '@' | '\t'));
    let guarded = if needs_formula_guard {
        format!("\t{value}")
    } else {
        value
    };

    let needs_quoting = guarded.contains(',')
        || guarded.contains('"')
        || guarded.contains('\n')
        || guarded.contains('\r');

    if needs_quoting {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

fn write_text(report: &ComparisonReport<'_>, writer: &mut impl Write) -> Result<()> {
    writeln!(writer, "WinDiff Comparison")?;
    writeln!(writer, "==================")?;
    writeln!(
        writer,
        "Before: {} ({:?})",
        report.before.captured_at, report.before.status
    )?;
    writeln!(
        writer,
        "After:  {} ({:?})",
        report.after.captured_at, report.after.status
    )?;
    writeln!(
        writer,
        "Coverage: legacy snapshots do not establish complete registry coverage."
    )?;
    writeln!(
        writer,
        "Registry view: not recorded in legacy snapshots; 32/64-bit views are not distinguished."
    )?;
    if report.incomplete {
        writeln!(
            writer,
            "Processing: INCOMPLETE — observations nested beyond the depth limit were omitted."
        )?;
    }
    writeln!(writer)?;

    let counts = &report.counts;
    writeln!(
        writer,
        "Summary: Added={} Removed={} Modified={} Unchanged={} Uncertain={} (total={})",
        counts.added,
        counts.removed,
        counts.modified,
        counts.unchanged,
        counts.uncertain,
        counts.total()
    )?;
    writeln!(writer)?;

    let detailed: Vec<_> = report
        .entries
        .iter()
        .filter(|entry| entry.classification != Classification::Unchanged)
        .collect();

    if detailed.is_empty() {
        writeln!(
            writer,
            "No added, removed, modified, or uncertain observations."
        )?;
    } else {
        writeln!(writer, "Changes and uncertain observations:")?;
        for entry in detailed {
            writeln!(
                writer,
                "  [{:?}] {}\\{}  (value name: {:?})",
                entry.classification,
                hive_label(entry.identity.root),
                entry.key_path,
                entry.value_name,
            )?;
            write_side(writer, "before", &entry.before)?;
            write_side(writer, "after", &entry.after)?;
            if let Some(reason) = &entry.reason {
                writeln!(writer, "      reason: {reason}")?;
            }
        }
    }

    writer.flush()?;
    Ok(())
}

fn write_side(writer: &mut impl Write, label: &str, side: &SideValue<'_>) -> Result<()> {
    write!(writer, "      {label}: ")?;
    let mut parts: Vec<String> = Vec::new();
    if side.observations.len() == 1 {
        parts.push(render_observation(side.observations[0]));
    } else if side.observations.len() > 1 {
        parts.push(format!(
            "CONFLICTING ({} successful observations)",
            side.observations.len()
        ));
        for raw in &side.observations {
            parts.push(format!("- {}", render_observation(raw)));
        }
    }
    if side.absent {
        parts.push("<absent; ValueNotFound>".to_string());
    }
    if let Some((first, rest)) = side.failures.split_first() {
        parts.push(format!("<read failed: {first:?}>"));
        for failure in rest {
            parts.push(format!("- {failure:?}"));
        }
    }
    if side.contradictory {
        parts.push("<observation contradicted its snapshot context>".to_string());
    }
    if side.unresolved {
        parts.push("<policy path could not be attributed to a hive>".to_string());
    }
    if parts.is_empty() {
        parts.push("<no observation>".to_string());
    }
    writeln!(writer, "{}", parts.join("\n        "))?;
    Ok(())
}

fn render_observation(raw: &RawRegistryValue) -> String {
    let type_name = type_name(raw.raw_type_id);
    let mut text = format!(
        "{} (type {id}, {len} bytes)",
        type_name,
        id = raw.raw_type_id,
        len = raw.raw_bytes.len()
    );
    text.push_str(&format!("\n        hex: {}", hex_preview(&raw.raw_bytes)));
    if let Some(decoded) = &raw.decoded {
        text.push_str(&format!("\n        decoded: {}", decoded_preview(decoded)));
    } else {
        text.push_str(&format!(
            "\n        decoded: <{}>",
            decoding_status_label(&raw.decoding_status)
        ));
    }
    text
}

fn hex_preview(bytes: &[u8]) -> String {
    let shown = bytes.len().min(HEX_PREVIEW_BYTES);
    let mut out = String::new();
    for byte in &bytes[..shown] {
        out.push_str(&format!("{byte:02X} "));
    }
    if bytes.len() > shown {
        out.push_str(&format!("... ({} of {} bytes shown)", shown, bytes.len()));
    }
    out
}

/// Append `text` to `out` within the `remaining` character budget. Returns true
/// when the budget was exhausted (the text was truncated).
fn push_bounded(out: &mut String, remaining: &mut usize, text: &str) -> bool {
    let count = text.chars().count();
    if count > *remaining {
        out.extend(text.chars().take(*remaining));
        *remaining = 0;
        true
    } else {
        out.push_str(text);
        *remaining -= count;
        false
    }
}

fn decoded_preview(value: &winview_core::RegistryValue) -> String {
    // Render a bounded preview directly from the value instead of formatting the
    // entire payload (which may be a large binary blob, string, or multi-string)
    // before truncating it.
    let mut out = String::new();
    let mut remaining = DECODED_PREVIEW_CHARS;
    let mut truncated;

    match value {
        winview_core::RegistryValue::String(text)
        | winview_core::RegistryValue::ExpandString(text) => {
            truncated = push_bounded(&mut out, &mut remaining, text);
        }
        winview_core::RegistryValue::Dword(number) => {
            truncated = push_bounded(&mut out, &mut remaining, &number.to_string());
        }
        winview_core::RegistryValue::Qword(number) => {
            truncated = push_bounded(&mut out, &mut remaining, &number.to_string());
        }
        winview_core::RegistryValue::Binary(bytes) => {
            truncated = push_bounded(&mut out, &mut remaining, "[");
            for (index, byte) in bytes.iter().enumerate() {
                if remaining == 0 {
                    truncated = true;
                    break;
                }
                if index > 0 && !truncated {
                    truncated = push_bounded(&mut out, &mut remaining, ", ");
                }
                if !truncated {
                    truncated = push_bounded(&mut out, &mut remaining, &byte.to_string());
                }
            }
            if !truncated {
                truncated = push_bounded(&mut out, &mut remaining, "]");
            }
        }
        winview_core::RegistryValue::MultiString(parts) => {
            truncated = push_bounded(&mut out, &mut remaining, "[");
            for (index, part) in parts.iter().enumerate() {
                if remaining == 0 {
                    truncated = true;
                    break;
                }
                if index > 0 && !truncated {
                    truncated = push_bounded(&mut out, &mut remaining, ", ");
                }
                if !truncated {
                    truncated = push_bounded(&mut out, &mut remaining, part);
                }
            }
            if !truncated {
                truncated = push_bounded(&mut out, &mut remaining, "]");
            }
        }
    }

    if truncated {
        out.push_str("... (truncated)");
    }
    out
}

fn decoding_status_label(status: &winview_core::DecodingStatus) -> String {
    match status {
        winview_core::DecodingStatus::Decoded => "decoded".to_string(),
        winview_core::DecodingStatus::Malformed { reason } => format!("malformed: {reason}"),
        winview_core::DecodingStatus::UnknownType => "unknown type".to_string(),
    }
}

fn hive_label(root: winview_core::RootKey) -> &'static str {
    match root {
        winview_core::RootKey::Hkcu => "HKCU",
        winview_core::RootKey::Hklm => "HKLM",
    }
}

fn type_name(raw_type_id: u32) -> String {
    match raw_type_id {
        1 => "REG_SZ".to_string(),
        2 => "REG_EXPAND_SZ".to_string(),
        3 => "REG_BINARY".to_string(),
        4 => "REG_DWORD".to_string(),
        7 => "REG_MULTI_SZ".to_string(),
        11 => "REG_QWORD".to_string(),
        0 => "REG_NONE".to_string(),
        other => format!("REG_OTHER({other})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::Write;
    use winview_core::compare::{
        Classification, ComparisonCounts, ComparisonEntry, ComparisonReport, SnapshotSummary,
        ValueIdentity,
    };
    use winview_core::model::{
        DecodingStatus, DetectionMethod, InspectionSnapshot, InspectionStatus, KeySnapshot,
        ObservationSource, RawRegistryValue, RegistryValue, SnapshotMetadata, ValueReadResult,
    };
    use winview_core::registry::keys::RootKey;

    #[test]
    fn hex_preview_truncates_long_payloads() {
        let bytes = vec![0u8; 64];
        let preview = hex_preview(&bytes);
        assert!(preview.contains("32 of 64 bytes shown"));
    }

    #[test]
    fn type_name_maps_known_ids() {
        assert_eq!(type_name(4), "REG_DWORD");
        assert_eq!(type_name(11), "REG_QWORD");
        assert_eq!(type_name(999), "REG_OTHER(999)");
    }

    #[test]
    fn decoded_preview_truncates_large_binary() {
        let value = winview_core::RegistryValue::Binary(vec![1u8; 1_000_000]);
        let preview = decoded_preview(&value);
        assert!(preview.contains("truncated"));
        // The preview is bounded, not the size of the formatted payload.
        assert!(preview.len() < DECODED_PREVIEW_CHARS + 64);
    }

    #[test]
    fn decoded_preview_truncates_large_string() {
        let value = winview_core::RegistryValue::String("x".repeat(1_000_000));
        let preview = decoded_preview(&value);
        assert!(preview.contains("truncated"));
        assert!(preview.len() < DECODED_PREVIEW_CHARS + 64);
    }

    #[test]
    fn decoded_preview_truncates_large_multi_string() {
        let value =
            winview_core::RegistryValue::MultiString((0..10_000).map(|i| i.to_string()).collect());
        let preview = decoded_preview(&value);
        assert!(preview.contains("truncated"));
        assert!(preview.len() < DECODED_PREVIEW_CHARS + 64);
    }

    #[test]
    fn decoded_preview_keeps_small_values_intact() {
        let value = winview_core::RegistryValue::Dword(42);
        assert_eq!(decoded_preview(&value), "42");
        let binary = winview_core::RegistryValue::Binary(vec![1, 2, 3]);
        assert_eq!(decoded_preview(&binary), "[1, 2, 3]");
    }

    #[test]
    fn read_bounded_rejects_oversized_file_while_reading() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("snapshot.json");
        let mut file = File::create(&path).expect("create");
        file.write_all(&[0u8; 128]).expect("write");
        drop(file);

        let error = read_bounded(&path, 16).expect_err("must reject oversized input");
        assert!(error
            .to_string()
            .contains("exceeds the maximum import size"));
    }

    #[test]
    fn read_bounded_accepts_small_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("snapshot.json");
        let mut file = File::create(&path).expect("create");
        file.write_all(b"hello").expect("write");
        drop(file);

        let bytes = read_bounded(&path, 1024).expect("small file");
        assert_eq!(bytes, b"hello");
    }

    fn test_entry(
        classification: Classification,
        key_path: &str,
        value_name: &str,
    ) -> ComparisonEntry<'static> {
        ComparisonEntry {
            identity: ValueIdentity {
                root: RootKey::Hkcu,
                view: winview_core::compare::RegistryView::Unknown,
                key_path: key_path.to_string(),
                value_name: value_name.to_string(),
            },
            key_path: key_path.to_string(),
            value_name: value_name.to_string(),
            classification,
            before: SideValue {
                observations: Vec::new(),
                sources: Vec::new(),
                absent: false,
                failures: Vec::new(),
                contradictory: false,
                unresolved: false,
            },
            after: SideValue {
                observations: Vec::new(),
                sources: Vec::new(),
                absent: false,
                failures: Vec::new(),
                contradictory: false,
                unresolved: false,
            },
            reason: None,
        }
    }

    fn test_report(entries: Vec<ComparisonEntry<'static>>) -> ComparisonReport<'static> {
        ComparisonReport {
            before: SnapshotSummary {
                captured_at: "2026-01-01T00:00:00Z",
                status: &winview_core::model::InspectionStatus::Complete,
                windows_build: None,
                windows_ubr: None,
                detection_method: DetectionMethod::RegistryFallback,
            },
            after: SnapshotSummary {
                captured_at: "2026-01-02T00:00:00Z",
                status: &InspectionStatus::Complete,
                windows_build: None,
                windows_ubr: None,
                detection_method: DetectionMethod::RegistryFallback,
            },
            counts: ComparisonCounts::default(),
            registry_view_known: false,
            coverage_complete: false,
            incomplete: false,
            limitations: Vec::new(),
            entries,
        }
    }

    #[test]
    fn csv_output_has_header_and_rows() {
        let report = test_report(vec![
            test_entry(Classification::Added, r"Software\Test", "NewValue"),
            test_entry(Classification::Removed, r"Software\Test", "OldValue"),
        ]);

        let mut buf = Vec::new();
        write_csv(&report, &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();

        let lines: Vec<&str> = output.lines().collect();
        assert_eq!(lines[0], "classification,root,key_path,value_name,before_type,before_raw_bytes,before_decoded,before_absent,before_failures,after_type,after_raw_bytes,after_decoded,after_absent,after_failures,reason");
        assert_eq!(
            lines[1],
            "Added,HKCU,Software\\Test,NewValue,,,,false,,,,,false,,"
        );
        assert_eq!(
            lines[2],
            "Removed,HKCU,Software\\Test,OldValue,,,,false,,,,,false,,"
        );
    }

    #[test]
    fn csv_field_escapes_formula_injection() {
        assert_eq!(csv_field("=1+1".to_string()), "\t=1+1");
        assert_eq!(csv_field("+1+1".to_string()), "\t+1+1");
        assert_eq!(csv_field("-1+1".to_string()), "\t-1+1");
        assert_eq!(csv_field("@SUM(A1)".to_string()), "\t@SUM(A1)");
        assert_eq!(csv_field("\tevil".to_string()), "\t\tevil");
        // Normal values are not prefixed
        assert_eq!(csv_field("hello".to_string()), "hello");
        assert_eq!(csv_field("REG_DWORD".to_string()), "REG_DWORD");
    }

    #[test]
    fn csv_field_quotes_special_characters() {
        assert_eq!(csv_field("a,b".to_string()), "\"a,b\"");
        assert_eq!(csv_field(r#"a"b"#.to_string()), "\"a\"\"b\"");
        assert_eq!(csv_field("a\nb".to_string()), "\"a\nb\"");
        assert_eq!(csv_field("a\rb".to_string()), "\"a\rb\"");
        // Plain values are not quoted
        assert_eq!(csv_field("plain".to_string()), "plain");
    }

    #[test]
    fn csv_decoded_preview_for_csv_bounded() {
        let value = RegistryValue::Dword(42);
        let preview = decoded_preview_for_csv(Some(&value));
        assert_eq!(preview, "42");

        let large = RegistryValue::Binary(vec![0u8; 10_000]);
        let preview = decoded_preview_for_csv(Some(&large));
        assert!(preview.contains("... (truncated)"));
        assert!(preview.len() < 200);

        let none = decoded_preview_for_csv(None);
        assert_eq!(none, "");
    }

    #[test]
    fn csv_output_includes_absent_flag() {
        let mut entry = test_entry(Classification::Removed, r"Software\Test", "MissingValue");
        entry.before.absent = true;

        let report = test_report(vec![entry]);
        let mut buf = Vec::new();
        write_csv(&report, &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();

        assert!(output.contains("true"));
    }

    fn generate_snapshot(count: usize, start_index: usize, root: RootKey) -> InspectionSnapshot {
        let mut bags = BTreeMap::new();
        for i in start_index..start_index + count {
            let key_path = format!(r"Software\Bench\Key{}", i);
            let value_name = format!("Value{}", i);
            let raw = RawRegistryValue {
                key_path: key_path.clone(),
                value_name: value_name.clone(),
                root,
                raw_type_id: 4,
                raw_bytes: (i as u32).to_le_bytes().to_vec(),
                decoded: Some(RegistryValue::Dword(i as u32)),
                decoding_status: DecodingStatus::Decoded,
                source: ObservationSource::HkcuBags,
            };
            let mut key_snapshot = KeySnapshot::default();
            key_snapshot
                .values
                .insert(value_name, ValueReadResult::Success(raw));
            bags.insert(key_path, key_snapshot);
        }

        InspectionSnapshot {
            metadata: SnapshotMetadata {
                captured_at: "2026-01-01T00:00:00Z".to_string(),
                windows_build: Some(22631),
                windows_ubr: Some(1),
                windows_product_name: Some("SyntheticBench".to_string()),
                detection_method: DetectionMethod::RegistryFallback,
            },
            status: InspectionStatus::Complete,
            hkcu_folder_types: Default::default(),
            hklm_folder_types: Default::default(),
            bags,
            streams: Default::default(),
            clsid: Default::default(),
            policies: Default::default(),
            advanced: Default::default(),
            errors: Vec::new(),
        }
    }

    #[ignore]
    #[test]
    fn benchmark_import_and_compare_10k() {
        use std::time::Instant;
        use winview_core::import::import_winview_snapshot;

        let before = generate_snapshot(10_000, 0, RootKey::Hkcu);
        let after = generate_snapshot(10_000, 0, RootKey::Hkcu); // identical → all unchanged

        let before_json = serde_json::to_string(&before).unwrap();
        let after_json = serde_json::to_string(&after).unwrap();

        let mut import_times = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            let _ = import_winview_snapshot(before_json.as_bytes()).unwrap();
            import_times.push(start.elapsed());
        }
        import_times.sort();
        let import_median = import_times[1];

        let before_snap = import_winview_snapshot(before_json.as_bytes())
            .unwrap()
            .snapshot;
        let after_snap = import_winview_snapshot(after_json.as_bytes())
            .unwrap()
            .snapshot;

        let mut compare_times = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            let _ = compare(&before_snap, &after_snap);
            compare_times.push(start.elapsed());
        }
        compare_times.sort();
        let compare_median = compare_times[1];

        eprintln!(
            "BENCH 10k unchanged-heavy: import_median={:?}, compare_median={:?}, json_size_before={}, json_size_after={}",
            import_median, compare_median, before_json.len(), after_json.len()
        );
    }

    #[ignore]
    #[test]
    fn benchmark_import_and_compare_100k() {
        use std::time::Instant;
        use winview_core::import::import_winview_snapshot;

        let before = generate_snapshot(100_000, 0, RootKey::Hkcu);
        let after = generate_snapshot(100_000, 0, RootKey::Hkcu); // identical → all unchanged

        let before_json = serde_json::to_string(&before).unwrap();
        let after_json = serde_json::to_string(&after).unwrap();

        let mut import_times = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            let _ = import_winview_snapshot(before_json.as_bytes()).unwrap();
            import_times.push(start.elapsed());
        }
        import_times.sort();
        let import_median = import_times[1];

        let before_snap = import_winview_snapshot(before_json.as_bytes())
            .unwrap()
            .snapshot;
        let after_snap = import_winview_snapshot(after_json.as_bytes())
            .unwrap()
            .snapshot;

        let mut compare_times = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            let _ = compare(&before_snap, &after_snap);
            compare_times.push(start.elapsed());
        }
        compare_times.sort();
        let compare_median = compare_times[1];

        eprintln!(
            "BENCH 100k unchanged-heavy: import_median={:?}, compare_median={:?}, json_size_before={}, json_size_after={}",
            import_median, compare_median, before_json.len(), after_json.len()
        );
    }

    // 1M records (~310 MB JSON) exceed the 64 MiB bounded import limit and are rejected rather
    // than truncated. Not supported within existing resource limits; documented in ROADMAP.md.
}
