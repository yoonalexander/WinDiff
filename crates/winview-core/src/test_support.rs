// winview-core/src/test_support.rs

use crate::compare::RegistryView;
use crate::envelope::CoverageEvidence;
use crate::model::{
    DecodingStatus, InspectionError, InspectionSnapshot, InspectionStatus, KeyPresence,
    KeySnapshot, ObservationSource, RawRegistryValue, ReadError, RegistryValue, ValueReadResult,
};
use crate::registry::keys::{RootKey, ValueTypeName};
use crate::registry::traits::{RegistryError, RegistryKey, RegistryReader, RegistryResult};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use time;

const MAX_DEPTH: usize = 32;
#[allow(dead_code)]
const MAX_KEYS_PER_DOMAIN: usize = 50_000;
const MAX_VALUES_PER_KEY: usize = 1_000;
const MAX_VALUE_BYTES: usize = 1_048_576;
#[allow(dead_code)]
const MAX_SNAPSHOT_BYTES: usize = 50 * 1024 * 1024;

struct SnapshotBudget {
    captured_bytes: usize,
    max_bytes: usize,
}

impl SnapshotBudget {
    fn new(max_bytes: usize) -> Self {
        Self {
            captured_bytes: 0,
            max_bytes,
        }
    }

    fn try_capture(&mut self, bytes: usize) -> bool {
        let Some(next) = self.captured_bytes.checked_add(bytes) else {
            return false;
        };

        if next > self.max_bytes {
            return false;
        }

        self.captured_bytes = next;
        true
    }
}

struct TraversalBudget {
    visited_keys: usize,
    max_keys: usize,
    limit_exceeded: bool,
    max_values_per_key: usize,
    max_value_bytes: usize,
}

impl TraversalBudget {
    fn new(max_keys: usize) -> Self {
        Self {
            visited_keys: 0,
            max_keys,
            limit_exceeded: false,
            max_values_per_key: MAX_VALUES_PER_KEY,
            max_value_bytes: MAX_VALUE_BYTES,
        }
    }

    fn record_visit(&mut self) {
        self.visited_keys += 1;
    }

    fn is_exhausted(&self) -> bool {
        self.visited_keys >= self.max_keys
    }
}

fn check_value_size(
    root: RootKey,
    path: &str,
    value_name: &str,
    actual_bytes: usize,
    max_bytes: usize,
) -> Option<InspectionError> {
    if actual_bytes <= max_bytes {
        return None;
    }

    Some(InspectionError {
        key_path: path.to_string(),
        root,
        operation: "value_size_limit".to_string(),
        error: format!(
            "Registry value {:?} contains {} bytes, exceeding the {} byte limit",
            value_name, actual_bytes, max_bytes
        ),
    })
}

fn check_snapshot_budget(
    budget: &mut SnapshotBudget,
    root: RootKey,
    path: &str,
    value_name: &str,
    actual_bytes: usize,
) -> Option<InspectionError> {
    if budget.try_capture(actual_bytes) {
        return None;
    }

    Some(InspectionError {
        key_path: path.to_string(),
        root,
        operation: "snapshot_size_limit".to_string(),
        error: format!(
            "Registry value {:?} contains {} bytes; \
             captured data is already {} of {} bytes",
            value_name, actual_bytes, budget.captured_bytes, budget.max_bytes
        ),
    })
}

fn record_value_read_error(
    errors: &mut Vec<InspectionError>,
    root: RootKey,
    path: &str,
    value_name: &str,
    error: &RegistryError,
    optional: bool,
) {
    if optional && matches!(error, RegistryError::ValueNotFound { .. }) {
        return;
    }

    errors.push(InspectionError {
        key_path: path.to_string(),
        root,
        operation: "get_value".to_string(),
        error: format!("Registry value {:?}: {}", value_name, error),
    });
}

fn registry_error_to_read_error(error: &RegistryError) -> ReadError {
    match error {
        RegistryError::KeyNotFound { path, .. } => ReadError::KeyNotFound { path: path.clone() },
        RegistryError::ValueNotFound { name, .. } => {
            ReadError::ValueNotFound { name: name.clone() }
        }
        RegistryError::AccessDenied { path, .. } => ReadError::AccessDenied { path: path.clone() },
        _ => ReadError::Other(error.to_string()),
    }
}

#[allow(clippy::too_many_arguments)]
fn inspect_key_tree(
    reader: &dyn RegistryReader,
    root: RootKey,
    path: &str,
    source: ObservationSource,
    target: &mut BTreeMap<String, KeySnapshot>,
    key_prefix: &str,
    presence: KeyPresence,
    depth: usize,
    budget: &mut TraversalBudget,
    snapshot_budget: &mut SnapshotBudget,
) {
    let map_key = if key_prefix.is_empty() {
        path.to_string()
    } else {
        format!("{}\\{}", key_prefix, path)
    };

    if budget.limit_exceeded {
        return;
    }

    if depth >= MAX_DEPTH {
        let mut snapshot = KeySnapshot::default();
        snapshot.read_errors.push(InspectionError {
            key_path: path.to_string(),
            root,
            operation: "depth_limit".to_string(),
            error: format!("Maximum recursion depth ({}) exceeded", MAX_DEPTH),
        });
        target.insert(map_key, snapshot);
        return;
    }

    if budget.is_exhausted() {
        budget.limit_exceeded = true;

        let mut snapshot = KeySnapshot::default();
        snapshot.read_errors.push(InspectionError {
            key_path: path.to_string(),
            root,
            operation: "key_limit".to_string(),
            error: format!(
                "Maximum registry keys per domain ({}) exceeded",
                budget.max_keys
            ),
        });

        target.insert(map_key, snapshot);
        return;
    }

    budget.record_visit();

    let key_result = reader.open_key(root, path);

    let key = match key_result {
        Ok(k) => k,

        Err(RegistryError::KeyNotFound { .. }) if matches!(presence, KeyPresence::Optional) => {
            return;
        }

        Err(e) => {
            let mut snapshot = KeySnapshot::default();

            snapshot.read_errors.push(InspectionError {
                key_path: path.to_string(),
                root,
                operation: "open_key".to_string(),
                error: e.to_string(),
            });

            target.insert(map_key.clone(), snapshot);

            return;
        }
    };

    let mut snapshot = KeySnapshot::default();

    // Read values
    match key.enum_values() {
        Ok(values) => {
            if values.len() > budget.max_values_per_key {
                snapshot.read_errors.push(InspectionError {
                    key_path: path.to_string(),
                    root,
                    operation: "value_count_limit".to_string(),
                    error: format!(
                        "Maximum registry values per key ({}) exceeded; \
                         {} values omitted",
                        budget.max_values_per_key,
                        values.len() - budget.max_values_per_key
                    ),
                });
            }

            for (value_name, _type_name) in values.into_iter().take(budget.max_values_per_key) {
                let value_result = key.get_value(&value_name);
                let read_result = match value_result {
                    Ok((tn, raw_bytes, decoded, status)) => {
                        if let Some(error) = check_value_size(
                            root,
                            path,
                            &value_name,
                            raw_bytes.len(),
                            budget.max_value_bytes,
                        ) {
                            snapshot.read_errors.push(error);
                            continue;
                        }

                        if let Some(error) = check_snapshot_budget(
                            snapshot_budget,
                            root,
                            path,
                            &value_name,
                            raw_bytes.len(),
                        ) {
                            snapshot.read_errors.push(error);
                            continue;
                        }

                        let decoded_opt = match status {
                            DecodingStatus::Decoded => Some(decoded),
                            _ => None,
                        };
                        ValueReadResult::Success(RawRegistryValue {
                            key_path: path.to_string(),
                            value_name: value_name.clone(),
                            root,
                            raw_type_id: tn.to_raw_id(),
                            raw_bytes,
                            decoded: decoded_opt,
                            decoding_status: status,
                            source,
                        })
                    }
                    Err(e) => {
                        record_value_read_error(
                            &mut snapshot.read_errors,
                            root,
                            path,
                            &value_name,
                            &e,
                            false,
                        );

                        ValueReadResult::Failure(registry_error_to_read_error(&e))
                    }
                };
                snapshot.values.insert(value_name, read_result);
            }
        }
        Err(e) => {
            snapshot.read_errors.push(InspectionError {
                key_path: path.to_string(),
                root,
                operation: "enum_values".to_string(),
                error: e.to_string(),
            });
        }
    }

    // Recursively read subkeys (with depth limit)
    match key.enum_subkeys() {
        Ok(subkeys) => {
            for subkey_name in subkeys {
                let subkey_path = format!(r"{}\{}", path, subkey_name);
                inspect_key_tree(
                    reader,
                    root,
                    &subkey_path,
                    source,
                    &mut snapshot.subkeys,
                    "",
                    KeyPresence::Required,
                    depth + 1,
                    budget,
                    snapshot_budget,
                );
                if budget.limit_exceeded {
                    break;
                }
            }
        }
        Err(e) => {
            snapshot.read_errors.push(InspectionError {
                key_path: path.to_string(),
                root,
                operation: "enum_subkeys".to_string(),
                error: e.to_string(),
            });
        }
    }

    target.insert(map_key.clone(), snapshot);
}

/// In-memory fake registry for deterministic testing
/// Implements RegistryReader/RegistryKey traits using HashMap storage
impl Default for FakeRegistryReader {
    fn default() -> Self {
        Self::new()
    }
}

pub struct FakeRegistryReader {
    // (root, path) -> FakeRegistryKey
    keys: Arc<Mutex<BTreeMap<(RootKey, String), FakeRegistryKey>>>,
}

impl FakeRegistryReader {
    pub fn new() -> Self {
        Self {
            keys: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub fn insert_key(&self, root: RootKey, path: &str, key: FakeRegistryKey) {
        self.keys
            .lock()
            .unwrap()
            .insert((root, path.to_string()), key);
    }

    pub fn insert_value(
        &self,
        root: RootKey,
        path: &str,
        name: &str,
        type_id: u32,
        bytes: Vec<u8>,
        decoded: Option<RegistryValue>,
    ) {
        let mut keys = self.keys.lock().unwrap();
        let entry = keys.entry((root, path.to_string())).or_default();
        let status = if decoded.is_some() {
            DecodingStatus::Decoded
        } else {
            DecodingStatus::UnknownType
        };
        entry
            .values
            .insert(name.to_string(), (type_id, bytes, decoded, status));
    }
}

#[derive(Clone)]
pub struct FakeRegistryKey {
    pub values: BTreeMap<String, (u32, Vec<u8>, Option<RegistryValue>, DecodingStatus)>, // name -> (type_id, raw_bytes, decoded, status)
    pub subkeys: BTreeMap<String, FakeRegistryKey>,
}

impl Default for FakeRegistryKey {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeRegistryKey {
    pub fn new() -> Self {
        Self {
            values: BTreeMap::new(),
            subkeys: BTreeMap::new(),
        }
    }
}

impl RegistryReader for FakeRegistryReader {
    fn open_key(&self, root: RootKey, path: &str) -> RegistryResult<Box<dyn RegistryKey>> {
        let keys = self.keys.lock().unwrap();
        keys.get(&(root, path.to_string()))
            .map(|k| Box::new(FakeRegistryKeyHandle { inner: k.clone() }) as Box<dyn RegistryKey>)
            .ok_or(RegistryError::KeyNotFound {
                root,
                path: path.to_string(),
            })
    }

    fn enum_keys(&self, root: RootKey, path: &str) -> RegistryResult<Vec<String>> {
        let key = self.open_key(root, path)?;
        key.enum_subkeys()
    }

    fn get_value(
        &self,
        root: RootKey,
        path: &str,
        name: &str,
    ) -> RegistryResult<(ValueTypeName, Vec<u8>, RegistryValue, DecodingStatus)> {
        let key = self.open_key(root, path)?;
        key.get_value(name)
    }

    fn get_value_type(
        &self,
        root: RootKey,
        path: &str,
        name: &str,
    ) -> RegistryResult<ValueTypeName> {
        let key = self.open_key(root, path)?;
        key.get_value_type(name)
    }

    fn inspect_all(&self) -> RegistryResult<InspectionSnapshot> {
        // Return minimal valid snapshot for testing
        Ok(InspectionSnapshot::default())
    }

    fn inspect_scope(
        &self,
        root: RootKey,
        path: &str,
        view: RegistryView,
        limits: crate::registry::traits::ScopeCaptureLimits,
    ) -> RegistryResult<crate::registry::traits::ScopeCaptureResult> {
        if path.is_empty() || path.contains("..") || path.contains('*') || path.contains('?') {
            return Err(RegistryError::InvalidData("invalid scope path".into()));
        }
        let mut snapshot = InspectionSnapshot::default();
        snapshot.metadata.captured_at = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default();

        let mut snapshot_budget = SnapshotBudget::new(limits.max_snapshot_bytes);
        let mut traversal_budget = TraversalBudget::new(limits.max_keys);
        traversal_budget.max_values_per_key = limits.max_values_per_key;
        traversal_budget.max_value_bytes = limits.max_value_bytes;

        let source = match root {
            RootKey::Hkcu => ObservationSource::HkcuBags,
            RootKey::Hklm => ObservationSource::HklmPolicies,
        };

        let key_result = self.open_key(root, path);
        match key_result {
            Err(RegistryError::KeyNotFound { .. }) => {
                let coverage = CoverageEvidence::from_snapshot(&snapshot);
                return Ok(crate::registry::traits::ScopeCaptureResult {
                    coverage,
                    snapshot,
                    registry_view: view,
                    scope_path: path.to_string(),
                    root,
                });
            }
            Err(e) => {
                return Err(e);
            }
            Ok(_) => {
                inspect_key_tree(
                    self,
                    root,
                    path,
                    source,
                    &mut snapshot.bags,
                    "",
                    KeyPresence::Required,
                    0,
                    &mut traversal_budget,
                    &mut snapshot_budget,
                );
            }
        }

        finalize_inspection_status(&mut snapshot);

        let coverage = CoverageEvidence::from_snapshot(&snapshot);
        Ok(crate::registry::traits::ScopeCaptureResult {
            coverage,
            snapshot,
            registry_view: view,
            scope_path: path.to_string(),
            root,
        })
    }
}

struct FakeRegistryKeyHandle {
    inner: FakeRegistryKey,
}

impl RegistryKey for FakeRegistryKeyHandle {
    fn enum_values(&self) -> RegistryResult<Vec<(String, ValueTypeName)>> {
        Ok(self
            .inner
            .values
            .iter()
            .map(|(name, (type_id, _, _, _))| (name.clone(), type_id_to_name(*type_id)))
            .collect())
    }

    fn enum_subkeys(&self) -> RegistryResult<Vec<String>> {
        Ok(self.inner.subkeys.keys().cloned().collect())
    }

    fn get_value(
        &self,
        name: &str,
    ) -> RegistryResult<(ValueTypeName, Vec<u8>, RegistryValue, DecodingStatus)> {
        let (type_id, raw_bytes, decoded, status) =
            self.inner
                .values
                .get(name)
                .ok_or(RegistryError::ValueNotFound {
                    root: RootKey::Hkcu,
                    path: "".into(),
                    name: name.into(),
                })?;
        let decoded = decoded.clone().ok_or(RegistryError::InvalidData(
            "no decoded value in fake".into(),
        ))?;
        Ok((
            type_id_to_name(*type_id),
            raw_bytes.clone(),
            decoded,
            status.clone(),
        ))
    }

    fn get_value_type(&self, name: &str) -> RegistryResult<ValueTypeName> {
        let (type_id, _, _, _) =
            self.inner
                .values
                .get(name)
                .ok_or(RegistryError::ValueNotFound {
                    root: RootKey::Hkcu,
                    path: "".into(),
                    name: name.into(),
                })?;
        Ok(type_id_to_name(*type_id))
    }

    fn open_subkey(&self, name: &str) -> RegistryResult<Box<dyn RegistryKey>> {
        self.inner
            .subkeys
            .get(name)
            .map(|k| Box::new(FakeRegistryKeyHandle { inner: k.clone() }) as Box<dyn RegistryKey>)
            .ok_or(RegistryError::KeyNotFound {
                root: RootKey::Hkcu,
                path: name.into(),
            })
    }
}

fn type_id_to_name(id: u32) -> ValueTypeName {
    match id {
        1 => ValueTypeName::RegSz,
        2 => ValueTypeName::RegExpandSz,
        3 => ValueTypeName::RegBinary,
        4 => ValueTypeName::RegDword,
        7 => ValueTypeName::RegMultiSz,
        11 => ValueTypeName::RegQword,
        _ => ValueTypeName::Other(id),
    }
}

fn has_depth_limit_error(key: &KeySnapshot) -> bool {
    key.read_errors.iter().any(|e| e.operation == "depth_limit")
        || key.subkeys.values().any(has_depth_limit_error)
}

fn has_key_limit_error(key: &KeySnapshot) -> bool {
    key.read_errors.iter().any(|e| e.operation == "key_limit")
        || key.subkeys.values().any(has_key_limit_error)
}

fn snapshot_has_depth_limit(snapshot: &InspectionSnapshot) -> bool {
    [
        &snapshot.bags,
        &snapshot.streams,
        &snapshot.clsid,
        &snapshot.policies,
    ]
    .iter()
    .any(|map| map.values().any(has_depth_limit_error))
}

fn snapshot_has_key_limit(snapshot: &InspectionSnapshot) -> bool {
    snapshot
        .hkcu_folder_types
        .read_errors
        .iter()
        .any(|e| e.operation == "key_limit")
        || snapshot
            .hklm_folder_types
            .read_errors
            .iter()
            .any(|e| e.operation == "key_limit")
        || [
            &snapshot.bags,
            &snapshot.streams,
            &snapshot.clsid,
            &snapshot.policies,
        ]
        .iter()
        .any(|map| map.values().any(has_key_limit_error))
}

fn has_value_count_limit_error(key: &KeySnapshot) -> bool {
    key.read_errors
        .iter()
        .any(|e| e.operation == "value_count_limit")
        || key.subkeys.values().any(has_value_count_limit_error)
}

fn snapshot_has_value_count_limit(snapshot: &InspectionSnapshot) -> bool {
    [
        &snapshot.bags,
        &snapshot.streams,
        &snapshot.clsid,
        &snapshot.policies,
    ]
    .iter()
    .any(|map| map.values().any(has_value_count_limit_error))
}

fn has_value_size_limit_error(key: &KeySnapshot) -> bool {
    key.read_errors
        .iter()
        .any(|e| e.operation == "value_size_limit")
        || key.subkeys.values().any(has_value_size_limit_error)
}

fn snapshot_has_value_size_limit(snapshot: &InspectionSnapshot) -> bool {
    snapshot
        .hkcu_folder_types
        .read_errors
        .iter()
        .any(|e| e.operation == "value_size_limit")
        || snapshot
            .hklm_folder_types
            .read_errors
            .iter()
            .any(|e| e.operation == "value_size_limit")
        || has_value_size_limit_error(&snapshot.advanced)
        || [
            &snapshot.bags,
            &snapshot.streams,
            &snapshot.clsid,
            &snapshot.policies,
        ]
        .iter()
        .any(|map| map.values().any(has_value_size_limit_error))
}

fn has_snapshot_size_limit_error(key: &KeySnapshot) -> bool {
    key.read_errors
        .iter()
        .any(|e| e.operation == "snapshot_size_limit")
        || key.subkeys.values().any(has_snapshot_size_limit_error)
}

fn snapshot_has_snapshot_size_limit(snapshot: &InspectionSnapshot) -> bool {
    has_snapshot_size_limit_error(&snapshot.advanced)
        || snapshot
            .hkcu_folder_types
            .read_errors
            .iter()
            .any(|e| e.operation == "snapshot_size_limit")
        || snapshot
            .hklm_folder_types
            .read_errors
            .iter()
            .any(|e| e.operation == "snapshot_size_limit")
        || [
            &snapshot.bags,
            &snapshot.streams,
            &snapshot.clsid,
            &snapshot.policies,
        ]
        .iter()
        .any(|map| map.values().any(has_snapshot_size_limit_error))
}

fn finalize_inspection_status(snapshot: &mut InspectionSnapshot) {
    let total = count_snapshot_read_errors(snapshot);

    let has_data = snapshot_has_successful_observations(snapshot);

    if snapshot_has_depth_limit(snapshot) {
        snapshot.status = InspectionStatus::Partial {
            reason: "Maximum recursion depth exceeded".to_string(),
        };
    } else if snapshot_has_key_limit(snapshot) {
        snapshot.status = InspectionStatus::Partial {
            reason: "Maximum registry key count exceeded".to_string(),
        };
    } else if snapshot_has_value_count_limit(snapshot) {
        snapshot.status = InspectionStatus::Partial {
            reason: "Maximum registry values per key exceeded".to_string(),
        };
    } else if snapshot_has_value_size_limit(snapshot) {
        snapshot.status = InspectionStatus::Partial {
            reason: "Maximum individual registry value size exceeded".to_string(),
        };
    } else if snapshot_has_snapshot_size_limit(snapshot) {
        snapshot.status = InspectionStatus::Partial {
            reason: "Maximum captured snapshot size exceeded".to_string(),
        };
    } else if total == 0 {
        snapshot.status = InspectionStatus::Complete;
    } else if has_data {
        snapshot.status = InspectionStatus::Partial {
            reason: format!("{} read errors encountered", total),
        };
    } else {
        snapshot.status = InspectionStatus::Failed {
            error: format!("Inspection failed with {} errors", total),
        };
    }
}

fn count_key_read_errors(key: &KeySnapshot) -> usize {
    key.read_errors.len()
        + key
            .subkeys
            .values()
            .map(count_key_read_errors)
            .sum::<usize>()
}

fn count_folder_types_read_errors(folder_types: &crate::model::FolderTypesSnapshot) -> usize {
    folder_types.read_errors.len()
        + folder_types
            .types
            .values()
            .map(|folder| folder.read_errors.len())
            .sum::<usize>()
}

fn count_snapshot_read_errors(snapshot: &InspectionSnapshot) -> usize {
    snapshot.errors.len()
        + count_folder_types_read_errors(&snapshot.hkcu_folder_types)
        + count_folder_types_read_errors(&snapshot.hklm_folder_types)
        + count_key_read_errors(&snapshot.advanced)
        + [
            &snapshot.bags,
            &snapshot.streams,
            &snapshot.clsid,
            &snapshot.policies,
        ]
        .iter()
        .map(|domain| domain.values().map(count_key_read_errors).sum::<usize>())
        .sum::<usize>()
}

fn key_has_successful_observations(key: &KeySnapshot) -> bool {
    key.values
        .values()
        .any(|value| matches!(value, ValueReadResult::Success(_)))
        || key.subkeys.values().any(key_has_successful_observations)
}

fn folder_types_has_successful_observations(
    folder_types: &crate::model::FolderTypesSnapshot,
) -> bool {
    folder_types.types.values().any(|folder| {
        folder.canonical_name.is_some()
            || folder.top_views.values().any(|view| {
                view.raw_values
                    .values()
                    .any(|value| matches!(value, ValueReadResult::Success(_)))
            })
    })
}

fn snapshot_has_successful_observations(snapshot: &InspectionSnapshot) -> bool {
    folder_types_has_successful_observations(&snapshot.hkcu_folder_types)
        || folder_types_has_successful_observations(&snapshot.hklm_folder_types)
        || key_has_successful_observations(&snapshot.advanced)
        || [
            &snapshot.bags,
            &snapshot.streams,
            &snapshot.clsid,
            &snapshot.policies,
        ]
        .iter()
        .any(|domain| domain.values().any(key_has_successful_observations))
}
