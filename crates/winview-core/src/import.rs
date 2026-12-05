// winview-core/src/import.rs
//
// Minimal, bounded importer for the legacy `InspectionSnapshot` JSON format.
// It reuses the existing serialization models and rejects malformed,
// unsupported, oversized, or structurally excessive input instead of
// truncating it. It never invents coverage or registry-view metadata.

use crate::envelope::WinDiffSnapshot;
use crate::model::{FolderTypesSnapshot, InspectionSnapshot, KeySnapshot};
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use std::collections::HashSet;
use std::fmt;
use thiserror::Error;

/// Default resource limits for a single imported snapshot.
pub const DEFAULT_IMPORT_LIMITS: ImportLimits = ImportLimits {
    max_bytes: 64 * 1024 * 1024,
    max_depth: 64,
    max_values: 2_000_000,
};

/// Resource limits enforced during import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportLimits {
    /// Maximum accepted input size in bytes.
    pub max_bytes: u64,
    /// Maximum nested `subkeys` depth.
    pub max_depth: usize,
    /// Maximum total value observations across the whole snapshot.
    pub max_values: usize,
}

/// Error produced when a snapshot cannot be imported.
#[derive(Debug, Error)]
pub enum SnapshotImportError {
    #[error("input exceeds the maximum import size of {limit} bytes (found {found})")]
    TooLarge { limit: u64, found: u64 },

    #[error("snapshot JSON is malformed or not a valid InspectionSnapshot: {0}")]
    Json(String),

    #[error("snapshot nesting exceeds the maximum depth of {limit}")]
    TooDeep { limit: usize },

    #[error("snapshot contains more than {limit} value observations")]
    TooManyValues { limit: usize },
}

impl From<serde_json::Error> for SnapshotImportError {
    fn from(error: serde_json::Error) -> Self {
        SnapshotImportError::Json(error.to_string())
    }
}

/// Import a snapshot using the default resource limits.
pub fn import_snapshot(bytes: &[u8]) -> Result<InspectionSnapshot, SnapshotImportError> {
    import_snapshot_with_limits(bytes, DEFAULT_IMPORT_LIMITS)
}

/// Import a snapshot with explicit resource limits.
///
/// The byte limit is checked against the actual slice length (callers should
/// also enforce it while reading from disk). Structural limits are enforced by a
/// bounded walk that rejects rather than truncates.
pub fn import_snapshot_with_limits(
    bytes: &[u8],
    limits: ImportLimits,
) -> Result<InspectionSnapshot, SnapshotImportError> {
    let found = bytes.len() as u64;
    if found > limits.max_bytes {
        return Err(SnapshotImportError::TooLarge {
            limit: limits.max_bytes,
            found,
        });
    }

    // Reject duplicate JSON object keys before deserialization can silently keep
    // only the last value and drop a captured observation. This is a streaming
    // pass with O(depth) memory; it never includes key text in diagnostics.
    reject_duplicate_keys(bytes)?;

    let snapshot: InspectionSnapshot = serde_json::from_slice(bytes)?;

    validate_snapshot_structure(&snapshot, limits)?;

    Ok(snapshot)
}

/// Import a WinDiff snapshot envelope, falling back to legacy raw import.
///
/// The input is first treated as a versioned `WinDiffSnapshot` envelope. If it
/// does not deserialize as an envelope (for example a legacy raw
/// `InspectionSnapshot` JSON document, or an envelope missing required fields),
/// the importer falls back to [`import_snapshot`] so existing snapshots keep
/// working unchanged. The same byte, depth and value limits apply to the wrapped
/// snapshot in either case.
pub fn import_winview_snapshot(bytes: &[u8]) -> Result<WinDiffSnapshot, SnapshotImportError> {
    import_winview_snapshot_with_limits(bytes, DEFAULT_IMPORT_LIMITS)
}

/// Import a WinDiff snapshot envelope with explicit resource limits.
pub fn import_winview_snapshot_with_limits(
    bytes: &[u8],
    limits: ImportLimits,
) -> Result<WinDiffSnapshot, SnapshotImportError> {
    let found = bytes.len() as u64;
    if found > limits.max_bytes {
        return Err(SnapshotImportError::TooLarge {
            limit: limits.max_bytes,
            found,
        });
    }

    // Reject duplicate JSON object keys before any deserialization, matching the
    // legacy importer's protection against silently dropping observations.
    reject_duplicate_keys(bytes)?;

    match serde_json::from_slice::<WinDiffSnapshot>(bytes) {
        Ok(envelope) => {
            validate_snapshot_structure(&envelope.snapshot, limits)?;
            Ok(envelope)
        }
        Err(_) => {
            // Not an envelope (or an envelope missing required fields): fall back
            // to the legacy raw `InspectionSnapshot` representation.
            let snapshot: InspectionSnapshot = serde_json::from_slice(bytes)?;
            validate_snapshot_structure(&snapshot, limits)?;
            Ok(WinDiffSnapshot::from_legacy(snapshot))
        }
    }
}

/// Enforce the structural resource limits on a deserialized snapshot.
fn validate_snapshot_structure(
    snapshot: &InspectionSnapshot,
    limits: ImportLimits,
) -> Result<(), SnapshotImportError> {
    let mut counter = Counter {
        values: 0,
        limit_values: limits.max_values,
    };
    counter.count_folder_types(&snapshot.hkcu_folder_types);
    counter.count_folder_types(&snapshot.hklm_folder_types);
    for key in snapshot.bags.values() {
        counter.count_key(key, 0, limits.max_depth)?;
    }
    for key in snapshot.streams.values() {
        counter.count_key(key, 0, limits.max_depth)?;
    }
    for key in snapshot.clsid.values() {
        counter.count_key(key, 0, limits.max_depth)?;
    }
    counter.count_key(&snapshot.advanced, 0, limits.max_depth)?;
    for key in snapshot.policies.values() {
        counter.count_key(key, 0, limits.max_depth)?;
    }
    counter.finish()
}

struct Counter {
    values: usize,
    limit_values: usize,
}

impl Counter {
    fn count_folder_types(&mut self, folder_types: &FolderTypesSnapshot) {
        for folder_type in folder_types.types.values() {
            for view in folder_type.top_views.values() {
                self.values += view.raw_values.len();
            }
        }
    }

    fn count_key(
        &mut self,
        key: &KeySnapshot,
        depth: usize,
        max_depth: usize,
    ) -> Result<(), SnapshotImportError> {
        if depth > max_depth {
            return Err(SnapshotImportError::TooDeep { limit: max_depth });
        }
        self.values += key.values.len();
        for child in key.subkeys.values() {
            self.count_key(child, depth + 1, max_depth)?;
        }
        Ok(())
    }

    fn finish(&self) -> Result<(), SnapshotImportError> {
        if self.values > self.limit_values {
            return Err(SnapshotImportError::TooManyValues {
                limit: self.limit_values,
            });
        }
        Ok(())
    }
}

/// Streaming validator that rejects duplicate JSON object keys at any nesting
/// depth. Duplicate keys would otherwise silently overwrite earlier captured
/// observations during deserialization. The error message never includes the
/// key text, so private registry contents are not exposed in diagnostics.
fn reject_duplicate_keys(bytes: &[u8]) -> Result<(), SnapshotImportError> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    DuplicateKeyValidator.deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(())
}

struct DuplicateKeyValidator;

impl<'de> DeserializeSeed<'de> for DuplicateKeyValidator {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(DuplicateKeyVisitor)
    }
}

struct DuplicateKeyVisitor;

impl<'de> Visitor<'de> for DuplicateKeyVisitor {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_bool<E>(self, _value: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _value: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _value: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _value: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E>(self, _value: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_string<E>(self, _value: String) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_none<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq.next_element_seed(DuplicateKeyValidator)?.is_some() {}
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key) {
                return Err(de::Error::custom(
                    "duplicate JSON object key; refusing to silently drop an observation",
                ));
            }
            map.next_value_seed(DuplicateKeyValidator)?;
        }
        Ok(())
    }
}

/// A structurally invalid input is rejected by serde; this helper exists so
/// callers can distinguish "not an object" shapes with a clear message.
pub fn ensure_object(bytes: &[u8]) -> Result<(), SnapshotImportError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    if value.is_object() {
        Ok(())
    } else {
        Err(SnapshotImportError::Json(
            "expected a JSON object for InspectionSnapshot".to_string(),
        ))
    }
}

impl PartialEq for SnapshotImportError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                SnapshotImportError::TooLarge { limit, found },
                SnapshotImportError::TooLarge {
                    limit: l2,
                    found: f2,
                },
            ) => limit == l2 && found == f2,
            (
                SnapshotImportError::TooDeep { limit },
                SnapshotImportError::TooDeep { limit: l2 },
            ) => limit == l2,
            (
                SnapshotImportError::TooManyValues { limit },
                SnapshotImportError::TooManyValues { limit: l2 },
            ) => limit == l2,
            (SnapshotImportError::Json(a), SnapshotImportError::Json(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for SnapshotImportError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DecodingStatus, ObservationSource, RawRegistryValue, RegistryValue, ValueReadResult,
    };
    use crate::registry::keys::RootKey;

    fn valid_snapshot() -> InspectionSnapshot {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.advanced.values.insert(
            "Value".to_string(),
            ValueReadResult::Success(RawRegistryValue {
                key_path: crate::registry::keys::paths::ADVANCED.to_string(),
                value_name: "Value".to_string(),
                root: RootKey::Hkcu,
                raw_type_id: 4,
                raw_bytes: 1u32.to_le_bytes().to_vec(),
                decoded: Some(RegistryValue::Dword(1)),
                decoding_status: DecodingStatus::Decoded,
                source: ObservationSource::HkcuAdvanced,
            }),
        );
        snapshot
    }

    fn valid_snapshot_json() -> Vec<u8> {
        serde_json::to_vec(&valid_snapshot()).unwrap()
    }

    #[test]
    fn imports_valid_snapshot() {
        let bytes = valid_snapshot_json();
        let snapshot = import_snapshot(&bytes).expect("valid snapshot");
        assert!(snapshot.advanced.values.contains_key("Value"));
    }

    #[test]
    fn rejects_malformed_json() {
        let error = import_snapshot(b"{ not json ").unwrap_err();
        assert!(matches!(error, SnapshotImportError::Json(_)));
    }

    #[test]
    fn rejects_non_object_json() {
        let error = import_snapshot(b"[1, 2, 3]").unwrap_err();
        assert!(matches!(error, SnapshotImportError::Json(_)));
    }

    #[test]
    fn rejects_oversized_input() {
        let bytes = valid_snapshot_json();
        let limits = ImportLimits {
            max_bytes: 4,
            max_depth: 64,
            max_values: 2_000_000,
        };
        let error = import_snapshot_with_limits(&bytes, limits).unwrap_err();
        assert!(matches!(error, SnapshotImportError::TooLarge { .. }));
    }

    #[test]
    fn rejects_too_many_values() {
        let mut snapshot = InspectionSnapshot::default();
        for i in 0..5 {
            snapshot.advanced.values.insert(
                format!("V{i}"),
                ValueReadResult::Success(RawRegistryValue {
                    key_path: crate::registry::keys::paths::ADVANCED.to_string(),
                    value_name: format!("V{i}"),
                    root: RootKey::Hkcu,
                    raw_type_id: 4,
                    raw_bytes: 0u32.to_le_bytes().to_vec(),
                    decoded: Some(RegistryValue::Dword(0)),
                    decoding_status: DecodingStatus::Decoded,
                    source: ObservationSource::HkcuAdvanced,
                }),
            );
        }
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let limits = ImportLimits {
            max_bytes: 64 * 1024 * 1024,
            max_depth: 64,
            max_values: 2,
        };
        let error = import_snapshot_with_limits(&bytes, limits).unwrap_err();
        assert!(matches!(error, SnapshotImportError::TooManyValues { .. }));
    }

    #[test]
    fn rejects_too_deep_nesting() {
        // Build a deeply nested subkeys chain.
        let mut leaf = KeySnapshot::default();
        leaf.values.insert(
            "V".to_string(),
            ValueReadResult::Success(RawRegistryValue {
                key_path: "P".to_string(),
                value_name: "V".to_string(),
                root: RootKey::Hkcu,
                raw_type_id: 4,
                raw_bytes: 0u32.to_le_bytes().to_vec(),
                decoded: Some(RegistryValue::Dword(0)),
                decoding_status: DecodingStatus::Decoded,
                source: ObservationSource::HkcuBags,
            }),
        );
        let mut current = leaf;
        for i in 0..10 {
            let mut parent = KeySnapshot::default();
            parent.subkeys.insert(format!("K{i}"), current);
            current = parent;
        }
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert("P".to_string(), current);
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let limits = ImportLimits {
            max_bytes: 64 * 1024 * 1024,
            max_depth: 3,
            max_values: 2_000_000,
        };
        let error = import_snapshot_with_limits(&bytes, limits).unwrap_err();
        assert!(matches!(error, SnapshotImportError::TooDeep { .. }));
    }

    #[test]
    fn ensure_object_accepts_objects() {
        assert!(ensure_object(&valid_snapshot_json()).is_ok());
        assert!(ensure_object(b"[]").is_err());
    }

    #[test]
    fn rejects_duplicate_top_level_keys() {
        let error = reject_duplicate_keys(br#"{"a": 1, "a": 2}"#).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("duplicate JSON object key"));
        // The duplicate key text must not leak into diagnostics.
        assert!(!message.contains("\"a\""));
    }

    #[test]
    fn rejects_duplicate_nested_keys() {
        let error = reject_duplicate_keys(br#"{"outer": {"inner": 1, "inner": 2}}"#).unwrap_err();
        assert!(error.to_string().contains("duplicate JSON object key"));
    }

    #[test]
    fn accepts_unique_keys() {
        assert!(reject_duplicate_keys(br#"{"a": 1, "b": [1, 2, 3], "c": {"d": null}}"#).is_ok());
    }

    #[test]
    fn import_rejects_duplicate_value_keys() {
        let text = String::from_utf8(valid_snapshot_json()).unwrap();
        let corrupted = text.replace("\"values\":{", "\"values\":{\"Dup\":null,\"Dup\":null,");
        let error = import_snapshot(corrupted.as_bytes()).unwrap_err();
        assert!(matches!(error, SnapshotImportError::Json(_)));
        assert!(error.to_string().contains("duplicate JSON object key"));
    }

    #[test]
    fn malformed_registry_payload_is_preserved() {
        // A structurally valid snapshot whose value payload is malformed must
        // still import; the malformed payload stays a raw observation.
        let text = String::from_utf8(valid_snapshot_json()).unwrap();
        let corrupted = text.replace(
            "\"status\":\"Decoded\"",
            "\"status\":\"Malformed\",\"detail\":{\"reason\":\"bad\"}",
        );
        let snapshot =
            import_snapshot(corrupted.as_bytes()).expect("malformed payload still imports");
        assert!(snapshot.advanced.values.contains_key("Value"));
    }

    #[test]
    fn unknown_fields_are_ignored_for_compatibility() {
        let text = String::from_utf8(valid_snapshot_json()).unwrap();
        let extended = text.replace("\"errors\":[]", "\"errors\":[],\"futureField\":123");
        let snapshot = import_snapshot(extended.as_bytes()).expect("unknown fields ignored");
        assert!(snapshot.advanced.values.contains_key("Value"));
    }

    #[test]
    fn imports_winview_envelope_round_trip() {
        use crate::envelope::{WinDiffSnapshot, EXPLORER_PRESET_SCOPE};

        let envelope = WinDiffSnapshot::new(valid_snapshot(), EXPLORER_PRESET_SCOPE);
        let bytes = serde_json::to_vec(&envelope).unwrap();

        let parsed = import_winview_snapshot(&bytes).expect("valid envelope");
        assert_eq!(parsed.schema_version, envelope.schema_version);
        assert_eq!(parsed.scope, EXPLORER_PRESET_SCOPE);
        assert_eq!(parsed.captured_at, envelope.captured_at);
        assert!(parsed.snapshot.advanced.values.contains_key("Value"));
    }

    #[test]
    fn winview_import_falls_back_to_legacy_raw_snapshot() {
        // A raw legacy `InspectionSnapshot` (no envelope) still imports.
        let bytes = valid_snapshot_json();
        let parsed = import_winview_snapshot(&bytes).expect("legacy raw snapshot");
        assert!(parsed.snapshot.advanced.values.contains_key("Value"));
        assert_eq!(parsed.scope, crate::envelope::LEGACY_IMPORT_SCOPE);
    }

    #[test]
    fn winview_import_envelope_missing_fields_falls_back_to_legacy() {
        // A document that looks envelope-ish but is missing required envelope
        // fields must fall back to legacy import rather than erroring outright.
        // Here a valid legacy snapshot carries an extra `schema_version` field
        // (unknown to `InspectionSnapshot`, ignored) but no `snapshot` field, so
        // envelope deserialization fails and the legacy path succeeds.
        let text = String::from_utf8(valid_snapshot_json()).unwrap();
        let extended = text.replacen('{', "{\"schema_version\":1,", 1);
        let parsed = import_winview_snapshot(extended.as_bytes())
            .expect("missing envelope fields falls back to legacy import");
        assert!(parsed.snapshot.advanced.values.contains_key("Value"));
    }

    #[test]
    fn winview_import_rejects_oversized_envelope_input() {
        use crate::envelope::{WinDiffSnapshot, EXPLORER_PRESET_SCOPE};

        let envelope = WinDiffSnapshot::new(valid_snapshot(), EXPLORER_PRESET_SCOPE);
        let bytes = serde_json::to_vec(&envelope).unwrap();
        let limits = ImportLimits {
            max_bytes: 4,
            max_depth: 64,
            max_values: 2_000_000,
        };
        let error = import_winview_snapshot_with_limits(&bytes, limits).unwrap_err();
        assert!(matches!(error, SnapshotImportError::TooLarge { .. }));
    }

    #[test]
    fn winview_import_rejects_malformed_json() {
        let error = import_winview_snapshot(b"{ not json ").unwrap_err();
        assert!(matches!(error, SnapshotImportError::Json(_)));
    }

    #[test]
    fn winview_import_rejects_duplicate_keys_in_envelope() {
        use crate::envelope::{WinDiffSnapshot, EXPLORER_PRESET_SCOPE};

        let envelope = WinDiffSnapshot::new(valid_snapshot(), EXPLORER_PRESET_SCOPE);
        let text = String::from_utf8(serde_json::to_vec(&envelope).unwrap()).unwrap();
        let corrupted = text.replacen('{', "{\"duplicate\":1,\"duplicate\":2,", 1);
        let error = import_winview_snapshot(corrupted.as_bytes()).unwrap_err();
        assert!(matches!(error, SnapshotImportError::Json(_)));
        assert!(error.to_string().contains("duplicate JSON object key"));
    }
}
