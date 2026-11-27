// winview-core/src/import.rs
//
// Minimal, bounded importer for the legacy `InspectionSnapshot` JSON format.
// It reuses the existing serialization models and rejects malformed,
// unsupported, oversized, or structurally excessive input instead of
// truncating it. It never invents coverage or registry-view metadata.

use crate::model::{FolderTypesSnapshot, InspectionSnapshot, KeySnapshot};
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

    let snapshot: InspectionSnapshot = serde_json::from_slice(bytes)?;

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
    counter.finish()?;

    Ok(snapshot)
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

    fn valid_snapshot_json() -> Vec<u8> {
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
        serde_json::to_vec(&snapshot).unwrap()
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
}
