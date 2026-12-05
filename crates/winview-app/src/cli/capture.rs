// winview-app/src/cli/capture.rs
//
// `capture <output>` — capture the read-only Explorer preset snapshot and save
// it as a versioned WinDiff snapshot envelope. The destination is created with
// overwrite prevention: an existing file is never overwritten. No registry
// writes are performed.

use anyhow::{Context, Result};
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use winview_core::envelope::{WinDiffSnapshot, EXPLORER_PRESET_SCOPE};
use winview_core::RegistryReader;

/// Capture the Explorer preset into a WinDiff snapshot envelope.
///
/// Shared by the CLI `capture` command and the GUI capture screen so both paths
/// reuse the same read-only capture engine and envelope construction.
pub(crate) fn capture_envelope() -> Result<WinDiffSnapshot> {
    let reader = winview_registry::WindowsRegistryReader;
    let snapshot = reader
        .inspect_all()
        .context("failed to capture the read-only registry snapshot")?;
    Ok(WinDiffSnapshot::new(snapshot, EXPLORER_PRESET_SCOPE))
}

/// Serialize a WinDiff snapshot envelope to `output`, never overwriting an
/// existing file. A failed write may leave an incomplete new file; the write is
/// not atomic.
pub(crate) fn write_envelope(envelope: &WinDiffSnapshot, output: &Path) -> Result<()> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .with_context(|| {
            format!(
                "Could not create capture file '{}'. \
                 Existing files are never overwritten.",
                output.display()
            )
        })?;

    let mut writer = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, envelope)
        .with_context(|| format!("Failed to write capture file '{}'.", output.display()))?;
    writeln!(writer)
        .with_context(|| format!("Failed to finalize capture file '{}'.", output.display()))?;
    writer
        .flush()
        .with_context(|| format!("Failed to flush capture file '{}'.", output.display()))?;

    Ok(())
}

/// `capture <output>` command entry point.
pub fn run_capture(output: &Path) -> Result<ExitCode> {
    let envelope = capture_envelope()?;
    write_envelope(&envelope, output)?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use winview_core::envelope::WinDiffSnapshot;
    use winview_core::model::{
        DecodingStatus, InspectionSnapshot, ObservationSource, RawRegistryValue, RegistryValue,
        ValueReadResult,
    };
    use winview_core::RootKey;

    fn synthetic_envelope() -> WinDiffSnapshot {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.metadata.captured_at = "2026-12-05T00:00:00Z".into();
        snapshot.advanced.values.insert(
            "Value".into(),
            ValueReadResult::Success(RawRegistryValue {
                key_path: "Software\\WinDiff\\Test".into(),
                value_name: "Value".into(),
                root: RootKey::Hkcu,
                raw_type_id: 4,
                raw_bytes: 1u32.to_le_bytes().to_vec(),
                decoded: Some(RegistryValue::Dword(1)),
                decoding_status: DecodingStatus::Decoded,
                source: ObservationSource::HkcuAdvanced,
            }),
        );
        WinDiffSnapshot::new(snapshot, EXPLORER_PRESET_SCOPE)
    }

    #[test]
    fn writes_valid_envelope_to_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("capture.json");

        write_envelope(&synthetic_envelope(), &path).expect("write new capture");

        let bytes = fs::read(&path).unwrap();
        let parsed: WinDiffSnapshot = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.scope, EXPLORER_PRESET_SCOPE);
        assert!(parsed.snapshot.advanced.values.contains_key("Value"));
    }

    #[test]
    fn refuses_to_overwrite_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing.json");
        fs::write(&path, b"sentinel-bytes").unwrap();

        let error = write_envelope(&synthetic_envelope(), &path)
            .expect_err("existing files must never be overwritten");

        assert!(error
            .to_string()
            .contains("Existing files are never overwritten"));
        assert_eq!(fs::read(&path).unwrap(), b"sentinel-bytes");
    }

    #[test]
    fn errors_when_parent_dir_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join("capture.json");

        let error = write_envelope(&synthetic_envelope(), &path)
            .expect_err("missing parent directory must produce an error");

        assert!(error.to_string().contains("Could not create capture file"));
    }
}
