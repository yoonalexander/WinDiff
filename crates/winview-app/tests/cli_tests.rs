// crates/winview-app/tests/cli_tests.rs

#[cfg(test)]
mod cli_tests {
    use std::process::Command;

    fn get_binary() -> &'static str {
        env!("CARGO_BIN_EXE_winview-app")
    }

    #[test]
    fn cli_help_works() {
        let binary_path = get_binary();

        let output = Command::new(binary_path)
            .arg("--help")
            .output()
            .expect("Failed to run CLI binary");
        assert!(
            output.status.success(),
            "CLI --help failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("inspect"));
        assert!(stdout.contains("dump"));
        assert!(stdout.contains("export"));
    }

    #[test]
    fn cli_dump_outputs_valid_snapshot() {
        use winview_core::model::{InspectionSnapshot, InspectionStatus};

        let output = Command::new(get_binary())
            .args(["dump", "--format", "json"])
            .output()
            .expect("Failed to run CLI binary");

        let snapshot: InspectionSnapshot =
            serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
                panic!(
                    "Invalid JSON snapshot: {}; stderr: {}",
                    error,
                    String::from_utf8_lossy(&output.stderr)
                )
            });

        let expected_code = match snapshot.status {
            InspectionStatus::Complete => 0,
            InspectionStatus::Partial { .. } => 3,
            InspectionStatus::Failed { .. } => 1,
        };

        assert_eq!(output.status.code(), Some(expected_code));

        assert!(!snapshot.metadata.captured_at.is_empty());
    }

    #[test]
    fn cli_invalid_subcommand_returns_error() {
        let binary_path = get_binary();

        let output = Command::new(binary_path)
            .arg("nonexistent-command")
            .output()
            .expect("Failed to run CLI binary");
        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn cli_version_flag_works() {
        let binary_path = get_binary();

        let output = Command::new(binary_path)
            .arg("--version")
            .output()
            .expect("Failed to run CLI binary");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn cli_unsupported_format_returns_error() {
        let output = Command::new(get_binary())
            .args(["dump", "--format", "xml"])
            .output()
            .expect("Failed to run CLI binary");

        assert!(output.stdout.is_empty());

        let stderr = String::from_utf8_lossy(&output.stderr);

        assert!(stderr.contains("Unsupported format: xml"));

        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn cli_subcommand_help_works() {
        for command in ["inspect", "dump", "export"] {
            let output = Command::new(get_binary())
                .args([command, "--help"])
                .output()
                .expect("Failed to run CLI binary");

            assert!(output.status.success(), "Help failed for {command}");

            let stdout = String::from_utf8_lossy(&output.stdout);

            assert!(stdout.contains(command));
            assert!(stdout.contains("Usage:"));
        }
    }

    #[test]
    fn cli_inspect_outputs_human_readable_summary() {
        let output = Command::new(get_binary())
            .arg("inspect")
            .output()
            .expect("Failed to run CLI binary");

        let stdout = String::from_utf8(output.stdout).expect("Expected UTF-8 output");

        for expected in [
            "WinDiff Inspection Snapshot",
            "Captured at:",
            "Status:",
            "HKCU Folder Types:",
            "HKLM Folder Types:",
            "Bags:",
            "Streams:",
            "Advanced:",
            "CLSID:",
            "Policies:",
            "Errors:",
        ] {
            assert!(
                stdout.contains(expected),
                "Missing summary field: {expected}"
            );
        }

        let status = stdout
            .lines()
            .find_map(|line| line.strip_prefix("Status: "))
            .expect("Missing inspection status");

        let expected_code = if status == "Complete" {
            0
        } else if status.starts_with("Partial {") {
            3
        } else if status.starts_with("Failed {") {
            1
        } else {
            panic!("Unexpected inspection status: {status}");
        };

        assert_eq!(output.status.code(), Some(expected_code));
    }

    #[test]
    fn cli_gui_help_respects_feature() {
        let output = Command::new(get_binary())
            .args(["gui", "--help"])
            .output()
            .expect("Failed to run CLI binary");

        #[cfg(feature = "gui")]
        {
            assert_eq!(output.status.code(), Some(0));

            let stdout = String::from_utf8_lossy(&output.stdout);

            assert!(stdout.contains("gui"));

            assert!(stdout.contains("Launch the read-only desktop inspector"));
        }

        #[cfg(not(feature = "gui"))]
        {
            assert_eq!(output.status.code(), Some(2));

            assert!(output.stdout.is_empty());
        }
    }

    fn fixture(relative: &str) -> String {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(relative)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn cli_compare_identical_fixtures_exit_zero() {
        let before = fixture("identical/before.json");
        let after = fixture("identical/after.json");
        let output = Command::new(get_binary())
            .args(["compare", before.as_str(), after.as_str()])
            .output()
            .expect("Failed to run CLI binary");

        assert_eq!(output.status.code(), Some(0));

        let stdout = String::from_utf8_lossy(&output.stdout);

        assert!(stdout.contains("WinDiff Comparison"));
        assert!(stdout.contains("Unchanged=2"));
        assert!(stdout.contains("No added, removed, modified, or uncertain observations."));
    }

    #[test]
    fn cli_compare_changes_json_is_valid_and_counts() {
        let before = fixture("changes/before.json");
        let after = fixture("changes/after.json");
        let output = Command::new(get_binary())
            .args([
                "compare",
                before.as_str(),
                after.as_str(),
                "--format",
                "json",
            ])
            .output()
            .expect("Failed to run CLI binary");

        assert_eq!(output.status.code(), Some(0));

        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
                panic!(
                    "invalid JSON: {error}; stderr: {}",
                    String::from_utf8_lossy(&output.stderr)
                )
            });

        let counts = &report["counts"];
        assert_eq!(counts["added"].as_u64(), Some(1));
        assert_eq!(counts["removed"].as_u64(), Some(1));
        assert_eq!(counts["modified"].as_u64(), Some(3));
        assert_eq!(counts["unchanged"].as_u64(), Some(10));
        assert_eq!(counts["uncertain"].as_u64(), Some(3));
        assert_eq!(report["registry_view_known"].as_bool(), Some(false));
        assert_eq!(report["coverage_complete"].as_bool(), Some(false));

        // Entries are present and sorted by identity (deterministic).
        let entries = report["entries"].as_array().expect("entries array");
        assert_eq!(entries.len(), 18);
    }

    #[test]
    fn cli_compare_output_is_deterministic() {
        let before = fixture("changes/before.json");
        let after = fixture("changes/after.json");
        let args = [
            "compare",
            before.as_str(),
            after.as_str(),
            "--format",
            "json",
        ];
        let first = Command::new(get_binary()).args(args).output().unwrap();
        let second = Command::new(get_binary()).args(args).output().unwrap();
        assert_eq!(first.stdout, second.stdout);
    }

    #[test]
    fn cli_compare_malformed_returns_nonzero() {
        let before = fixture("invalid/malformed.json");
        let after = fixture("changes/after.json");
        let output = Command::new(get_binary())
            .args(["compare", before.as_str(), after.as_str()])
            .output()
            .expect("Failed to run CLI binary");

        assert_ne!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty());
    }

    #[test]
    fn cli_compare_unsupported_shape_returns_nonzero() {
        let before = fixture("invalid/unsupported.json");
        let after = fixture("changes/after.json");
        let output = Command::new(get_binary())
            .args(["compare", before.as_str(), after.as_str()])
            .output()
            .expect("Failed to run CLI binary");

        assert_ne!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty());
    }

    #[test]
    fn cli_compare_missing_file_returns_nonzero() {
        let before = fixture("does-not-exist.json");
        let after = fixture("changes/after.json");
        let output = Command::new(get_binary())
            .args(["compare", before.as_str(), after.as_str()])
            .output()
            .expect("Failed to run CLI binary");

        assert_ne!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty());
    }

    #[test]
    fn cli_compare_unsupported_format_returns_two() {
        let before = fixture("changes/before.json");
        let after = fixture("changes/after.json");
        let output = Command::new(get_binary())
            .args([
                "compare",
                before.as_str(),
                after.as_str(),
                "--format",
                "xml",
            ])
            .output()
            .expect("Failed to run CLI binary");

        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }

    #[test]
    fn import_and_compare_fixtures_via_production_paths() {
        use winview_core::compare::compare;
        use winview_core::import::import_snapshot;

        let before = import_snapshot(&std::fs::read(fixture("changes/before.json")).unwrap())
            .expect("import before");
        let after = import_snapshot(&std::fs::read(fixture("changes/after.json")).unwrap())
            .expect("import after");

        let report = compare(&before, &after);

        assert_eq!(report.counts.added, 1);
        assert_eq!(report.counts.removed, 1);
        assert_eq!(report.counts.modified, 3);
        assert_eq!(report.counts.uncertain, 3);
    }

    #[test]
    fn cli_compare_help_mentions_compare() {
        let output = Command::new(get_binary())
            .args(["compare", "--help"])
            .output()
            .expect("Failed to run CLI binary");

        assert_eq!(output.status.code(), Some(0));

        let stdout = String::from_utf8_lossy(&output.stdout);

        assert!(stdout.contains("before"));
        assert!(stdout.contains("after"));
    }

    #[test]
    fn cli_capture_writes_valid_envelope() {
        use winview_core::envelope::WinDiffSnapshot;

        let dir = tempfile::tempdir().expect("tempdir");
        let output_path = dir.path().join("capture.json");

        let output = Command::new(get_binary())
            .arg("capture")
            .arg(&output_path)
            .output()
            .expect("Failed to run CLI binary");

        assert!(
            output.status.success(),
            "capture failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let bytes = std::fs::read(&output_path).expect("capture file written");
        let envelope: WinDiffSnapshot = serde_json::from_slice(&bytes)
            .unwrap_or_else(|error| panic!("invalid envelope JSON: {error}"));

        assert_eq!(envelope.schema_version, 1);
        assert!(envelope.scope.contains("Explorer preset"));
        assert!(!envelope.captured_at.is_empty());
    }

    #[test]
    fn cli_capture_refuses_to_overwrite_existing_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let output_path = dir.path().join("existing.json");
        std::fs::write(&output_path, b"sentinel-bytes").expect("seed existing file");

        let output = Command::new(get_binary())
            .arg("capture")
            .arg(&output_path)
            .output()
            .expect("Failed to run CLI binary");

        assert_ne!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty());

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("Existing files are never overwritten"));

        assert_eq!(
            std::fs::read(&output_path).expect("read existing file"),
            b"sentinel-bytes"
        );
    }

    #[test]
    fn cli_capture_help_mentions_output() {
        let output = Command::new(get_binary())
            .args(["capture", "--help"])
            .output()
            .expect("Failed to run CLI binary");

        assert_eq!(output.status.code(), Some(0));

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.to_lowercase().contains("output"));
        assert!(stdout.contains("Usage:"));
    }

    #[test]
    fn cli_compare_accepts_envelope_files() {
        use winview_core::envelope::{WinDiffSnapshot, EXPLORER_PRESET_SCOPE};
        use winview_core::import::import_snapshot;

        let dir = tempfile::tempdir().expect("tempdir");

        // Wrap the legacy "changes" fixtures in WinDiff envelopes, then compare
        // the envelopes. This proves the capture -> compare workflow works with
        // the versioned envelope format, not only legacy raw snapshots.
        let before_legacy =
            import_snapshot(&std::fs::read(fixture("changes/before.json")).unwrap())
                .expect("import before fixture");
        let after_legacy = import_snapshot(&std::fs::read(fixture("changes/after.json")).unwrap())
            .expect("import after fixture");

        let before_path = dir.path().join("before-envelope.json");
        let after_path = dir.path().join("after-envelope.json");
        std::fs::write(
            &before_path,
            serde_json::to_vec(&WinDiffSnapshot::new(before_legacy, EXPLORER_PRESET_SCOPE))
                .unwrap(),
        )
        .unwrap();
        std::fs::write(
            &after_path,
            serde_json::to_vec(&WinDiffSnapshot::new(after_legacy, EXPLORER_PRESET_SCOPE)).unwrap(),
        )
        .unwrap();

        let output = Command::new(get_binary())
            .args([
                "compare",
                before_path.to_str().unwrap(),
                after_path.to_str().unwrap(),
                "--format",
                "json",
            ])
            .output()
            .expect("Failed to run CLI binary");

        assert_eq!(output.status.code(), Some(0));

        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let counts = &report["counts"];
        assert_eq!(counts["added"].as_u64(), Some(1));
        assert_eq!(counts["removed"].as_u64(), Some(1));
        assert_eq!(counts["modified"].as_u64(), Some(3));
        assert_eq!(counts["unchanged"].as_u64(), Some(10));
        assert_eq!(counts["uncertain"].as_u64(), Some(3));
    }
}
