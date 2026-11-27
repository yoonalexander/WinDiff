// winview-app/src/cli/compare.rs

use anyhow::{bail, Context, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

use winview_core::compare::{compare, Classification, ComparisonReport, SideValue};
use winview_core::import::{import_snapshot, DEFAULT_IMPORT_LIMITS};
use winview_core::model::RawRegistryValue;

/// Maximum number of raw bytes shown in a text preview before truncation.
const HEX_PREVIEW_BYTES: usize = 32;
/// Maximum decoded text characters shown in a text preview.
const DECODED_PREVIEW_CHARS: usize = 120;

/// `compare <before.json> <after.json> [--format text|json]`
pub fn run_compare(before: &Path, after: &Path, format: &str) -> Result<ExitCode> {
    if format != "text" && format != "json" {
        eprintln!("Unsupported format: {format}");
        return Ok(ExitCode::from(2));
    }

    let before_bytes = read_bounded(before, DEFAULT_IMPORT_LIMITS.max_bytes)?;
    let after_bytes = read_bounded(after, DEFAULT_IMPORT_LIMITS.max_bytes)?;

    let before_snapshot = import_snapshot(&before_bytes)
        .with_context(|| format!("failed to import before snapshot {}", before.display()))?;
    let after_snapshot = import_snapshot(&after_bytes)
        .with_context(|| format!("failed to import after snapshot {}", after.display()))?;

    let report = compare(&before_snapshot, &after_snapshot);

    let stdout = std::io::stdout();
    let mut writer = stdout.lock();

    match format {
        "json" => write_json(&report, &mut writer)?,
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
    match side {
        SideValue::Observed(raw) => {
            write!(writer, "      {label}: {}", render_observation(raw))?;
        }
        SideValue::Conflict(raws) => {
            write!(
                writer,
                "      {label}: CONFLICTING ({} observations)",
                raws.len()
            )?;
            for raw in raws {
                write!(writer, "\n        - {}", render_observation(raw))?;
            }
        }
        SideValue::Absent => write!(writer, "      {label}: <absent; ValueNotFound>")?,
        SideValue::Failed(error) => write!(writer, "      {label}: <read failed: {error:?}>")?,
        SideValue::Missing => write!(writer, "      {label}: <no observation>")?,
    }
    writeln!(writer)?;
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

fn decoded_preview(value: &winview_core::RegistryValue) -> String {
    let full = format!("{value:?}");
    if full.chars().count() > DECODED_PREVIEW_CHARS {
        let truncated: String = full.chars().take(DECODED_PREVIEW_CHARS).collect();
        format!("{truncated}... (truncated)")
    } else {
        full
    }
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
    use std::io::Write;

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
}
