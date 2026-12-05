// winview-app/src/cli/capture_scope.rs

use anyhow::{Context, Result};
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use winview_core::envelope::WinDiffSnapshot;
use winview_core::registry::keys::RootKey;
use winview_core::registry::traits::{RegistryReader, ScopeCaptureLimits};
use winview_core::RegistryView;

pub fn run_capture_scope(
    root: &str,
    path: &str,
    view: RegistryView,
    output: &Path,
) -> Result<ExitCode> {
    let root_key = match root.to_ascii_uppercase().as_str() {
        "HKCU" => RootKey::Hkcu,
        "HKLM" => RootKey::Hklm,
        _ => anyhow::bail!("invalid registry root '{}': expected HKCU or HKLM", root),
    };
    if path.is_empty() {
        anyhow::bail!("scope path must not be empty");
    }
    if path.contains("..") || path.contains('*') || path.contains('?') {
        anyhow::bail!("invalid scope path '{}'", path);
    }

    let reader = winview_registry::WindowsRegistryReader;
    let result = reader
        .inspect_scope(root_key, path, view, ScopeCaptureLimits::default())
        .context("failed to capture scoped registry subtree")?;

    let scope_label = format!("{}\\{}", root.to_ascii_uppercase(), result.scope_path);
    let envelope = WinDiffSnapshot::new(result.snapshot, scope_label);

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
    serde_json::to_writer_pretty(&mut writer, &envelope)
        .with_context(|| format!("Failed to write capture file '{}'.", output.display()))?;
    writeln!(writer)?;
    writer.flush()?;
    Ok(ExitCode::SUCCESS)
}

/// Internal helper for tests — accepts a custom reader.
#[allow(dead_code)]
fn run_capture_scope_with_reader<R: RegistryReader>(
    reader: &R,
    root: RootKey,
    path: &str,
    view: RegistryView,
    output: &Path,
) -> Result<ExitCode> {
    if path.is_empty() {
        anyhow::bail!("scope path must not be empty");
    }
    if path.contains("..") || path.contains('*') || path.contains('?') {
        anyhow::bail!("invalid scope path '{}'", path);
    }

    let result = reader
        .inspect_scope(root, path, view, ScopeCaptureLimits::default())
        .context("failed to capture scoped registry subtree")?;

    let scope_label = format!("{:?}\\{}", root, result.scope_path);
    let envelope = WinDiffSnapshot::new(result.snapshot, scope_label);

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
    serde_json::to_writer_pretty(&mut writer, &envelope)
        .with_context(|| format!("Failed to write capture file '{}'.", output.display()))?;
    writeln!(writer)?;
    writer.flush()?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Read;
    use tempfile::tempdir;
    use winview_core::model::{DecodingStatus, RegistryValue};
    use winview_core::test_support::{FakeRegistryKey, FakeRegistryReader};

    #[test]
    fn rejects_invalid_root() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.json");
        let err = run_capture_scope("HKCR", "Software\\Test", RegistryView::default(), &path)
            .expect_err("invalid root");
        assert!(err.to_string().contains("invalid registry root"));
    }

    #[test]
    fn rejects_empty_path() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.json");
        let err =
            run_capture_scope("HKCU", "", RegistryView::default(), &path).expect_err("empty path");
        assert!(err.to_string().contains("must not be empty"));
    }

    #[test]
    fn rejects_traversal_path() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.json");
        let err = run_capture_scope("HKCU", "Software\\..\\X", RegistryView::default(), &path)
            .expect_err("traversal");
        assert!(err.to_string().contains("invalid scope path"));
    }

    #[test]
    fn rejects_wildcard_path() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.json");
        let err = run_capture_scope("HKCU", "Software\\*", RegistryView::default(), &path)
            .expect_err("wildcard");
        assert!(err.to_string().contains("invalid scope path"));
    }

    #[test]
    fn rejects_question_mark_path() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.json");
        let err = run_capture_scope("HKCU", "Software\\?", RegistryView::default(), &path)
            .expect_err("question mark");
        assert!(err.to_string().contains("invalid scope path"));
    }

    #[test]
    fn writes_valid_envelope_to_new_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("capture.json");

        let reader = FakeRegistryReader::new();
        let mut root_key = FakeRegistryKey::new();
        root_key.values.insert(
            "TestValue".to_string(),
            (
                4,
                42u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(42)),
                DecodingStatus::Decoded,
            ),
        );
        reader.insert_key(RootKey::Hkcu, r"Software\TestScope", root_key);

        let _ = run_capture_scope_with_reader(
            &reader,
            RootKey::Hkcu,
            r"Software\TestScope",
            RegistryView::default(),
            &path,
        )
        .unwrap();

        // Verify file exists and contains valid JSON envelope
        let mut file = File::open(&path).unwrap();
        let mut contents = String::new();
        file.read_to_string(&mut contents).unwrap();

        let envelope: WinDiffSnapshot = serde_json::from_str(&contents).unwrap();
        assert_eq!(envelope.schema_version, 1);
        assert_eq!(envelope.scope, r"Hkcu\Software\TestScope");
        assert!(envelope.coverage.has_successful_observations);
        assert_eq!(envelope.snapshot.bags.len(), 1);

        let scope_root = envelope.snapshot.bags.get(r"Software\TestScope").unwrap();
        let test_value = scope_root.values.get("TestValue").unwrap();
        match test_value {
            winview_core::model::ValueReadResult::Success(raw) => {
                assert_eq!(raw.decoded, Some(RegistryValue::Dword(42)));
            }
            _ => panic!("expected successful value"),
        }
    }

    #[test]
    fn refuses_to_overwrite_existing_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("capture.json");

        // Create the file first
        std::fs::write(&path, "existing content").unwrap();

        let reader = FakeRegistryReader::new();
        let mut root_key = FakeRegistryKey::new();
        root_key.values.insert(
            "TestValue".to_string(),
            (
                4,
                42u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(42)),
                DecodingStatus::Decoded,
            ),
        );
        reader.insert_key(RootKey::Hkcu, r"Software\TestScope", root_key);

        let err = run_capture_scope_with_reader(
            &reader,
            RootKey::Hkcu,
            r"Software\TestScope",
            RegistryView::default(),
            &path,
        )
        .expect_err("should refuse to overwrite");
        assert!(err
            .to_string()
            .contains("Existing files are never overwritten"));
    }

    #[test]
    fn captures_empty_scope_when_key_not_found() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("capture.json");

        let reader = FakeRegistryReader::new();
        // Don't insert the key — it doesn't exist

        let _ = run_capture_scope_with_reader(
            &reader,
            RootKey::Hkcu,
            r"Software\NonExistent",
            RegistryView::default(),
            &path,
        )
        .unwrap();

        let mut file = File::open(&path).unwrap();
        let mut contents = String::new();
        file.read_to_string(&mut contents).unwrap();

        let envelope: WinDiffSnapshot = serde_json::from_str(&contents).unwrap();
        assert_eq!(envelope.schema_version, 1);
        assert_eq!(envelope.scope, r"Hkcu\Software\NonExistent");
        assert!(!envelope.coverage.has_successful_observations);
        assert_eq!(envelope.snapshot.bags.len(), 0);
    }
}
