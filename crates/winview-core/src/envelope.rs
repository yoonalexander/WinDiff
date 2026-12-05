// winview-core/src/envelope.rs
//
// Minimal versioned WinDiff snapshot envelope. Wraps the inherited
// `InspectionSnapshot` with a schema version, capture time, capture scope and
// coverage evidence derived from the snapshot's own recorded limit events and
// read errors. Legacy raw `InspectionSnapshot` JSON remains importable; see
// `import::import_winview_snapshot`.

use crate::inspection::snapshot_has_successful_observations;
use crate::model::{FolderTypesSnapshot, InspectionError, InspectionSnapshot, KeySnapshot};
use serde::{Deserialize, Serialize};

/// Current WinDiff snapshot envelope schema version.
pub const WINDIFF_SNAPSHOT_SCHEMA_VERSION: u32 = 1;

/// Scope label for the built-in Explorer capture preset.
pub const EXPLORER_PRESET_SCOPE: &str =
    "Explorer preset: HKCU/HKLM FolderTypes, Bags, Streams, Advanced, CLSID, Policies";

/// Scope label attached to envelopes produced from a legacy raw snapshot import.
/// Legacy snapshots did not record an explicit scope or registry view.
pub const LEGACY_IMPORT_SCOPE: &str =
    "Legacy import: original capture scope and registry view were not recorded";

/// Coverage evidence derived from a snapshot's recorded limit events and errors.
///
/// Every field is computed from data actually present in the snapshot. Nothing
/// here manufactures coverage that the capture did not record: a legacy snapshot
/// with no recorded limit events simply reports zero limit events.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageEvidence {
    /// Number of recorded maximum-recursion-depth limit events.
    pub depth_limit_events: usize,
    /// Number of recorded maximum-keys-per-domain limit events.
    pub key_count_limit_events: usize,
    /// Number of recorded maximum-values-per-key limit events.
    pub value_count_limit_events: usize,
    /// Number of recorded maximum-value-size limit events.
    pub value_size_limit_events: usize,
    /// Number of recorded snapshot-size budget limit events.
    pub snapshot_size_limit_events: usize,
    /// Total recorded read errors across every domain (failed value reads that
    /// were recorded as `InspectionError`s, not bare `ValueNotFound` markers).
    pub error_count: usize,
    /// Whether at least one registry value or CanonicalName was captured
    /// successfully. Raw observations count even when undecodable.
    pub has_successful_observations: bool,
}

impl CoverageEvidence {
    /// Derive coverage evidence from a snapshot's own recorded data.
    pub fn from_snapshot(snapshot: &InspectionSnapshot) -> Self {
        let mut errors: Vec<&InspectionError> = Vec::new();
        collect_snapshot_errors(snapshot, &mut errors);

        let mut evidence = CoverageEvidence {
            error_count: errors.len(),
            has_successful_observations: snapshot_has_successful_observations(snapshot),
            ..CoverageEvidence::default()
        };

        for error in &errors {
            match error.operation.as_str() {
                "depth_limit" => evidence.depth_limit_events += 1,
                "key_limit" => evidence.key_count_limit_events += 1,
                "value_count_limit" => evidence.value_count_limit_events += 1,
                "value_size_limit" => evidence.value_size_limit_events += 1,
                "snapshot_size_limit" => evidence.snapshot_size_limit_events += 1,
                _ => {}
            }
        }

        evidence
    }

    /// True when any resource limit event was recorded.
    pub fn has_limit_events(&self) -> bool {
        self.depth_limit_events
            + self.key_count_limit_events
            + self.value_count_limit_events
            + self.value_size_limit_events
            + self.snapshot_size_limit_events
            > 0
    }
}

/// Versioned WinDiff snapshot envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinDiffSnapshot {
    /// Envelope schema version (currently 1).
    pub schema_version: u32,
    /// Capture time (ISO 8601 with timezone), copied from the snapshot metadata.
    pub captured_at: String,
    /// Human-readable capture scope description.
    pub scope: String,
    /// Coverage evidence derived from the wrapped snapshot.
    pub coverage: CoverageEvidence,
    /// The wrapped raw observation snapshot.
    pub snapshot: InspectionSnapshot,
}

impl WinDiffSnapshot {
    /// Wrap a freshly captured snapshot with the given scope label.
    pub fn new(snapshot: InspectionSnapshot, scope: impl Into<String>) -> Self {
        let captured_at = snapshot.metadata.captured_at.clone();
        let coverage = CoverageEvidence::from_snapshot(&snapshot);
        Self {
            schema_version: WINDIFF_SNAPSHOT_SCHEMA_VERSION,
            captured_at,
            scope: scope.into(),
            coverage,
            snapshot,
        }
    }

    /// Wrap a legacy raw snapshot imported without an envelope.
    pub fn from_legacy(snapshot: InspectionSnapshot) -> Self {
        let captured_at = snapshot.metadata.captured_at.clone();
        let coverage = CoverageEvidence::from_snapshot(&snapshot);
        Self {
            schema_version: WINDIFF_SNAPSHOT_SCHEMA_VERSION,
            captured_at,
            scope: LEGACY_IMPORT_SCOPE.to_string(),
            coverage,
            snapshot,
        }
    }
}

fn collect_snapshot_errors<'a>(
    snapshot: &'a InspectionSnapshot,
    out: &mut Vec<&'a InspectionError>,
) {
    out.extend(snapshot.errors.iter());
    collect_folder_types_errors(&snapshot.hkcu_folder_types, out);
    collect_folder_types_errors(&snapshot.hklm_folder_types, out);
    collect_key_errors(&snapshot.advanced, out);
    for domain in [
        &snapshot.bags,
        &snapshot.streams,
        &snapshot.clsid,
        &snapshot.policies,
    ] {
        for key in domain.values() {
            collect_key_errors(key, out);
        }
    }
}

fn collect_folder_types_errors<'a>(
    folder_types: &'a FolderTypesSnapshot,
    out: &mut Vec<&'a InspectionError>,
) {
    out.extend(folder_types.read_errors.iter());
    for folder in folder_types.types.values() {
        out.extend(folder.read_errors.iter());
    }
}

fn collect_key_errors<'a>(key: &'a KeySnapshot, out: &mut Vec<&'a InspectionError>) {
    out.extend(key.read_errors.iter());
    for child in key.subkeys.values() {
        collect_key_errors(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DecodingStatus, InspectionError, ObservationSource, RawRegistryValue, RegistryValue,
        ValueReadResult,
    };
    use crate::registry::keys::RootKey;

    fn successful_value() -> ValueReadResult {
        ValueReadResult::Success(RawRegistryValue {
            key_path: "Software\\WinDiff\\Test".into(),
            value_name: "Value".into(),
            root: RootKey::Hkcu,
            raw_type_id: 4,
            raw_bytes: 1u32.to_le_bytes().to_vec(),
            decoded: Some(RegistryValue::Dword(1)),
            decoding_status: DecodingStatus::Decoded,
            source: ObservationSource::HkcuAdvanced,
        })
    }

    fn recorded_error(operation: &str) -> InspectionError {
        InspectionError {
            key_path: "Software\\WinDiff\\Test".into(),
            root: RootKey::Hkcu,
            operation: operation.into(),
            error: "injected limit event".into(),
        }
    }

    #[test]
    fn new_sets_schema_version_and_copies_capture_time() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.metadata.captured_at = "2026-12-05T00:00:00Z".into();
        snapshot
            .advanced
            .values
            .insert("Value".into(), successful_value());

        let envelope = WinDiffSnapshot::new(snapshot, EXPLORER_PRESET_SCOPE);

        assert_eq!(envelope.schema_version, WINDIFF_SNAPSHOT_SCHEMA_VERSION);
        assert_eq!(envelope.captured_at, "2026-12-05T00:00:00Z");
        assert_eq!(envelope.scope, EXPLORER_PRESET_SCOPE);
        assert!(envelope.coverage.has_successful_observations);
        assert_eq!(envelope.coverage.error_count, 0);
    }

    #[test]
    fn coverage_counts_limit_events_by_operation() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot
            .advanced
            .read_errors
            .push(recorded_error("depth_limit"));
        snapshot
            .advanced
            .read_errors
            .push(recorded_error("key_limit"));
        snapshot
            .advanced
            .read_errors
            .push(recorded_error("value_count_limit"));
        snapshot
            .advanced
            .read_errors
            .push(recorded_error("value_size_limit"));
        snapshot
            .advanced
            .read_errors
            .push(recorded_error("snapshot_size_limit"));
        snapshot.errors.push(recorded_error("open_key"));

        let coverage = CoverageEvidence::from_snapshot(&snapshot);

        assert_eq!(coverage.depth_limit_events, 1);
        assert_eq!(coverage.key_count_limit_events, 1);
        assert_eq!(coverage.value_count_limit_events, 1);
        assert_eq!(coverage.value_size_limit_events, 1);
        assert_eq!(coverage.snapshot_size_limit_events, 1);
        assert_eq!(coverage.error_count, 6);
        assert!(coverage.has_limit_events());
        assert!(!coverage.has_successful_observations);
    }

    #[test]
    fn coverage_walks_nested_subkeys() {
        let mut child = KeySnapshot::default();
        child.read_errors.push(recorded_error("key_limit"));

        let mut root = KeySnapshot::default();
        root.subkeys.insert("child".into(), child);

        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert("root".into(), root);

        let coverage = CoverageEvidence::from_snapshot(&snapshot);
        assert_eq!(coverage.key_count_limit_events, 1);
        assert_eq!(coverage.error_count, 1);
    }

    #[test]
    fn envelope_json_round_trip() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.metadata.captured_at = "2026-12-05T01:02:03Z".into();
        snapshot
            .advanced
            .values
            .insert("Value".into(), successful_value());

        let envelope = WinDiffSnapshot::new(snapshot, EXPLORER_PRESET_SCOPE);

        let bytes = serde_json::to_vec(&envelope).unwrap();
        let parsed: WinDiffSnapshot = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(parsed.schema_version, envelope.schema_version);
        assert_eq!(parsed.captured_at, envelope.captured_at);
        assert_eq!(parsed.scope, envelope.scope);
        assert_eq!(parsed.coverage, envelope.coverage);
        assert_eq!(
            serde_json::to_value(&parsed.snapshot).unwrap(),
            serde_json::to_value(&envelope.snapshot).unwrap()
        );
    }

    #[test]
    fn from_legacy_marks_scope_as_legacy() {
        let snapshot = InspectionSnapshot::default();
        let envelope = WinDiffSnapshot::from_legacy(snapshot);
        assert_eq!(envelope.scope, LEGACY_IMPORT_SCOPE);
        assert_eq!(envelope.schema_version, WINDIFF_SNAPSHOT_SCHEMA_VERSION);
    }
}
