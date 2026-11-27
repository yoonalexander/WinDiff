// winview-core/src/compare.rs
//
// Pure, deterministic comparison of two legacy `InspectionSnapshot` values.
// This module has no dependency on live registry access or the GUI. It borrows
// the input snapshots and never clones large raw payloads.

use crate::model::{
    DetectionMethod, InspectionSnapshot, InspectionStatus, KeySnapshot, ObservationSource,
    RawRegistryValue, ReadError, RegistryValue, ValueReadResult,
};
use crate::registry::keys::paths::{
    ADVANCED, EXPLORER_POLICIES, HKCU_FOLDER_TYPES, USER_COMDLG_PLACESBAR, USER_EXPLORER_POLICIES,
};
use crate::registry::keys::RootKey;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Registry view a value was captured from.
///
/// Legacy WinViewRs snapshots never record the registry view, so every imported
/// observation is [`RegistryView::Unknown`]. The variant exists so a future
/// capture format can record 32/64-bit views without merging incompatible ones.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum RegistryView {
    #[default]
    Unknown,
    View32,
    View64,
}

/// Physical identity of a registry value used for matching before/after.
///
/// `key_path` and `value_name` are normalized for case-insensitive comparison;
/// the original spelling is preserved separately on each observation and entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ValueIdentity {
    pub root: RootKey,
    pub view: RegistryView,
    pub key_path: String,
    pub value_name: String,
}

/// Final classification of a single registry value identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    Added,
    Removed,
    Modified,
    Unchanged,
    Uncertain,
}

/// Aggregate counts for every classification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonCounts {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub unchanged: usize,
    pub uncertain: usize,
}

impl ComparisonCounts {
    pub fn total(&self) -> usize {
        self.added + self.removed + self.modified + self.unchanged + self.uncertain
    }
}

/// One side's resolved evidence for an identity.
#[derive(Debug, Clone, Serialize)]
pub enum SideValue<'a> {
    /// One or more identical successful observations (deduplicated).
    Observed(&'a RawRegistryValue),
    /// Conflicting successful observations for the same identity.
    Conflict(Vec<&'a RawRegistryValue>),
    /// Explicit absence evidence (`ValueNotFound` for this exact value).
    Absent,
    /// A failed read that is not evidence of absence.
    Failed(&'a ReadError),
    /// No observation at all (legacy coverage is incomplete).
    Missing,
}

/// Compact before/after metadata for a snapshot.
#[derive(Debug, Clone, Serialize)]
pub struct SnapshotSummary<'a> {
    pub captured_at: &'a str,
    pub status: &'a InspectionStatus,
    pub windows_build: Option<u32>,
    pub windows_ubr: Option<u32>,
    pub detection_method: DetectionMethod,
}

/// A single compared registry value.
#[derive(Debug, Clone, Serialize)]
pub struct ComparisonEntry<'a> {
    pub identity: ValueIdentity,
    /// Original-spelling key path for display.
    pub key_path: String,
    /// Original-spelling value name (empty string = default value).
    pub value_name: String,
    pub classification: Classification,
    pub before: SideValue<'a>,
    pub after: SideValue<'a>,
    /// Present when the classification is `Uncertain`.
    pub reason: Option<String>,
    /// Provenance (deduplicated) of the observations backing this entry.
    pub sources: Vec<ObservationSource>,
}

/// The complete deterministic comparison result.
#[derive(Debug, Clone, Serialize)]
pub struct ComparisonReport<'a> {
    pub before: SnapshotSummary<'a>,
    pub after: SnapshotSummary<'a>,
    pub counts: ComparisonCounts,
    /// False for legacy snapshots, which never record the registry view.
    pub registry_view_known: bool,
    /// False for legacy snapshots, which do not establish complete coverage.
    pub coverage_complete: bool,
    pub limitations: Vec<String>,
    pub entries: Vec<ComparisonEntry<'a>>,
}

/// Normalize a registry name for case-insensitive identity matching.
///
/// Windows registry names are case-insensitive. Win32 compares them with an
/// invariant uppercase table (`RtlUpcaseUnicodeString`); this approximates that
/// with Unicode uppercase, which matches ASCII and common cases but is not a
/// byte-for-byte reimplementation of the Win32 table. Exotic code points are
/// handled conservatively by the comparison layer (conflicts become uncertain).
fn normalize_name(name: &str) -> String {
    name.to_uppercase()
}

#[derive(Default)]
struct Collected<'a> {
    successes: Vec<&'a RawRegistryValue>,
    absent_count: usize,
    failures: Vec<&'a ReadError>,
    display_key_path: String,
    display_value_name: String,
}

type SideIndex<'a> = BTreeMap<ValueIdentity, Collected<'a>>;

fn record<'a>(
    index: &mut SideIndex<'a>,
    identity: ValueIdentity,
    display_key_path: String,
    display_value_name: String,
    result: &'a ValueReadResult,
) {
    let entry = index.entry(identity).or_default();
    entry.display_key_path = display_key_path;
    entry.display_value_name = display_value_name;
    match result {
        ValueReadResult::Success(raw) => entry.successes.push(raw),
        ValueReadResult::Failure(ReadError::ValueNotFound { .. }) => entry.absent_count += 1,
        ValueReadResult::Failure(error) => entry.failures.push(error),
    }
}

/// Compute the identity and original-spelling display strings for a value slot.
fn identity_for(
    root_hint: RootKey,
    context_path: &str,
    value_name: &str,
    result: &ValueReadResult,
) -> (ValueIdentity, String, String) {
    match result {
        ValueReadResult::Success(raw) => (
            ValueIdentity {
                root: raw.root,
                view: RegistryView::Unknown,
                key_path: normalize_name(&raw.key_path),
                value_name: normalize_name(&raw.value_name),
            },
            raw.key_path.clone(),
            raw.value_name.clone(),
        ),
        ValueReadResult::Failure(_) => (
            ValueIdentity {
                root: root_hint,
                view: RegistryView::Unknown,
                key_path: normalize_name(context_path),
                value_name: normalize_name(value_name),
            },
            context_path.to_string(),
            value_name.to_string(),
        ),
    }
}

fn walk_key_snapshot<'a>(
    index: &mut SideIndex<'a>,
    snapshot: &'a KeySnapshot,
    root: RootKey,
    path: &str,
    depth: usize,
) {
    if depth > 256 {
        return;
    }
    for (value_name, result) in &snapshot.values {
        let (identity, display_path, display_name) = identity_for(root, path, value_name, result);
        record(index, identity, display_path, display_name, result);
    }
    for (child_path, child) in &snapshot.subkeys {
        walk_key_snapshot(index, child, root, child_path, depth + 1);
    }
}

fn walk_folder_types<'a>(
    index: &mut SideIndex<'a>,
    root: RootKey,
    folder_types: &'a crate::model::FolderTypesSnapshot,
) {
    for (guid, folder_type) in &folder_types.types {
        for (view_guid, view) in &folder_type.top_views {
            let context_path = format!(r"{}\{}\TopViews\{}", HKCU_FOLDER_TYPES, guid, view_guid);
            for (value_name, result) in &view.raw_values {
                let (identity, display_path, display_name) =
                    identity_for(root, &context_path, value_name, result);
                record(index, identity, display_path, display_name, result);
            }
        }
    }
}

/// Infer the hive for a top-level `policies` entry.
///
/// The inherited `policies` map mixes HKCU and HKLM observations, and a failed
/// value read does not carry its hive. Successful reads carry the authoritative
/// hive; this inference is only used for failed reads so they can still be
/// matched conservatively.
fn infer_policies_root(path: &str) -> RootKey {
    if path == EXPLORER_POLICIES || path.starts_with(&format!(r"{}\", EXPLORER_POLICIES)) {
        RootKey::Hklm
    } else {
        // USER_EXPLORER_POLICIES and USER_COMDLG_PLACESBAR (and any nested
        // subkeys) are HKCU. Default to HKCU for unknown legacy paths.
        let _ = (USER_EXPLORER_POLICIES, USER_COMDLG_PLACESBAR);
        RootKey::Hkcu
    }
}

fn index_side(snapshot: &InspectionSnapshot) -> SideIndex<'_> {
    let mut index = SideIndex::default();

    walk_folder_types(&mut index, RootKey::Hkcu, &snapshot.hkcu_folder_types);
    walk_folder_types(&mut index, RootKey::Hklm, &snapshot.hklm_folder_types);

    for (path, key) in &snapshot.bags {
        walk_key_snapshot(&mut index, key, RootKey::Hkcu, path, 0);
    }
    for (path, key) in &snapshot.streams {
        walk_key_snapshot(&mut index, key, RootKey::Hkcu, path, 0);
    }
    for (path, key) in &snapshot.clsid {
        walk_key_snapshot(&mut index, key, RootKey::Hkcu, path, 0);
    }
    walk_key_snapshot(&mut index, &snapshot.advanced, RootKey::Hkcu, ADVANCED, 0);
    for (path, key) in &snapshot.policies {
        let root = infer_policies_root(path);
        walk_key_snapshot(&mut index, key, root, path, 0);
    }

    index
}

enum Resolved<'a> {
    Single(&'a RawRegistryValue),
    Conflict(Vec<&'a RawRegistryValue>),
    Absent,
    Failed(&'a ReadError),
    Missing,
}

fn resolve<'a>(collected: Option<&Collected<'a>>) -> Resolved<'a> {
    let Some(collected) = collected else {
        return Resolved::Missing;
    };

    if !collected.successes.is_empty() {
        // Conflicting evidence (differing successes, or success mixed with a
        // failure/absence from an overlapping root) is reported conservatively.
        let first = collected.successes[0];
        let all_identical = collected
            .successes
            .iter()
            .all(|raw| raw.raw_type_id == first.raw_type_id && raw.raw_bytes == first.raw_bytes);
        if all_identical && collected.absent_count == 0 && collected.failures.is_empty() {
            Resolved::Single(first)
        } else {
            Resolved::Conflict(collected.successes.clone())
        }
    } else if collected.absent_count > 0 && collected.failures.is_empty() {
        Resolved::Absent
    } else if let Some(error) = collected.failures.first() {
        Resolved::Failed(error)
    } else {
        Resolved::Missing
    }
}

fn to_side<'a>(resolved: &Resolved<'a>) -> SideValue<'a> {
    match resolved {
        Resolved::Single(raw) => SideValue::Observed(raw),
        Resolved::Conflict(raws) => SideValue::Conflict(raws.clone()),
        Resolved::Absent => SideValue::Absent,
        Resolved::Failed(error) => SideValue::Failed(error),
        Resolved::Missing => SideValue::Missing,
    }
}

fn classify(before: &Resolved<'_>, after: &Resolved<'_>) -> (Classification, Option<String>) {
    use Classification::*;
    use Resolved::*;

    match (before, after) {
        (Single(b), Single(a)) => {
            if b.raw_type_id == a.raw_type_id && b.raw_bytes == a.raw_bytes {
                (Unchanged, None)
            } else {
                (Modified, None)
            }
        }
        (Single(_), Absent) => (Removed, None),
        (Absent, Single(_)) => (Added, None),
        (Absent, Absent) => (Unchanged, None),
        (Single(_), Missing) => (
            Uncertain,
            Some(
                "after snapshot has no observation for this value; absence is not established \
                 (legacy snapshots do not prove complete coverage)"
                    .to_string(),
            ),
        ),
        (Missing, Single(_)) => (
            Uncertain,
            Some(
                "before snapshot has no observation for this value; absence is not established \
                 (legacy snapshots do not prove complete coverage)"
                    .to_string(),
            ),
        ),
        (Single(_), Failed(error)) => (
            Uncertain,
            Some(format!(
                "after read failed and is not evidence of change: {error:?}"
            )),
        ),
        (Failed(error), Single(_)) => (
            Uncertain,
            Some(format!(
                "before read failed and is not evidence of change: {error:?}"
            )),
        ),
        (Conflict(_), _) | (_, Conflict(_)) => (
            Uncertain,
            Some("conflicting duplicate observations for the same identity".to_string()),
        ),
        (Failed(b), Failed(a)) => (
            Uncertain,
            Some(format!(
                "both sides failed to read this value: before={b:?}; after={a:?}"
            )),
        ),
        (Absent, Failed(error)) | (Failed(error), Absent) => (
            Uncertain,
            Some(format!("one side failed to read this value: {error:?}")),
        ),
        _ => (
            Uncertain,
            Some("insufficient evidence to classify this value".to_string()),
        ),
    }
}

fn collect_sources<'a>(before: &Resolved<'a>, after: &Resolved<'a>) -> Vec<ObservationSource> {
    let mut sources = Vec::new();
    for resolved in [before, after] {
        match resolved {
            Resolved::Single(raw) => sources.push(raw.source),
            Resolved::Conflict(raws) => sources.extend(raws.iter().map(|raw| raw.source)),
            _ => {}
        }
    }
    sources.sort_by_key(|source| format!("{source:?}"));
    sources.dedup();
    sources
}

fn display_from<'s, 'a>(
    before: Option<&'s Collected<'a>>,
    after: Option<&'s Collected<'a>>,
    identity: &ValueIdentity,
) -> (String, String) {
    if let Some(collected) = before {
        if !collected.display_key_path.is_empty() {
            return (
                collected.display_key_path.clone(),
                collected.display_value_name.clone(),
            );
        }
    }
    if let Some(collected) = after {
        if !collected.display_key_path.is_empty() {
            return (
                collected.display_key_path.clone(),
                collected.display_value_name.clone(),
            );
        }
    }
    (identity.key_path.clone(), identity.value_name.clone())
}

fn legacy_limitations() -> Vec<String> {
    vec![
        "Registry view (32/64-bit) was not recorded in legacy snapshots; incompatible views \
         cannot be distinguished."
            .to_string(),
        "Legacy snapshots do not establish complete registry coverage; unmatched values are \
         reported as uncertain rather than added/removed unless absence is explicitly evidenced."
            .to_string(),
        "Decoded values are explanatory only; comparison uses the numeric registry type ID and \
         exact raw bytes."
            .to_string(),
    ]
}

/// Compare two snapshots and produce a deterministic report.
pub fn compare<'a>(
    before: &'a InspectionSnapshot,
    after: &'a InspectionSnapshot,
) -> ComparisonReport<'a> {
    let before_index = index_side(before);
    let after_index = index_side(after);

    let mut identities: BTreeSet<ValueIdentity> = BTreeSet::new();
    identities.extend(before_index.keys().cloned());
    identities.extend(after_index.keys().cloned());

    let mut counts = ComparisonCounts::default();
    let mut entries = Vec::with_capacity(identities.len());

    for identity in identities {
        let before_collected = before_index.get(&identity);
        let after_collected = after_index.get(&identity);

        let before_resolved = resolve(before_collected);
        let after_resolved = resolve(after_collected);

        let (classification, reason) = classify(&before_resolved, &after_resolved);

        match classification {
            Classification::Added => counts.added += 1,
            Classification::Removed => counts.removed += 1,
            Classification::Modified => counts.modified += 1,
            Classification::Unchanged => counts.unchanged += 1,
            Classification::Uncertain => counts.uncertain += 1,
        }

        let (key_path, value_name) = display_from(before_collected, after_collected, &identity);
        let sources = collect_sources(&before_resolved, &after_resolved);

        entries.push(ComparisonEntry {
            identity,
            key_path,
            value_name,
            classification,
            before: to_side(&before_resolved),
            after: to_side(&after_resolved),
            reason,
            sources,
        });
    }

    ComparisonReport {
        before: SnapshotSummary {
            captured_at: &before.metadata.captured_at,
            status: &before.status,
            windows_build: before.metadata.windows_build,
            windows_ubr: before.metadata.windows_ubr,
            detection_method: before.metadata.detection_method,
        },
        after: SnapshotSummary {
            captured_at: &after.metadata.captured_at,
            status: &after.status,
            windows_build: after.metadata.windows_build,
            windows_ubr: after.metadata.windows_ubr,
            detection_method: after.metadata.detection_method,
        },
        counts,
        registry_view_known: false,
        coverage_complete: false,
        limitations: legacy_limitations(),
        entries,
    }
}

/// Explanatory decoded rendering is never used for equality; this helper exists
/// only so callers can display a decoded value when present.
pub fn decoded_is_explanatory(value: &RawRegistryValue) -> Option<&RegistryValue> {
    value.decoded.as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DecodingStatus, FolderTypeSnapshot, FolderTypesSnapshot, InspectionError, KeySnapshot,
        ObservationSource, SnapshotMetadata, ViewSnapshot,
    };
    use crate::registry::keys::ValueTypeName;

    fn success(
        root: RootKey,
        path: &str,
        name: &str,
        type_id: u32,
        bytes: Vec<u8>,
        decoded: Option<RegistryValue>,
        source: ObservationSource,
    ) -> ValueReadResult {
        let decoding_status = if decoded.is_some() {
            DecodingStatus::Decoded
        } else {
            DecodingStatus::UnknownType
        };
        ValueReadResult::Success(RawRegistryValue {
            key_path: path.to_string(),
            value_name: name.to_string(),
            root,
            raw_type_id: type_id,
            raw_bytes: bytes,
            decoded,
            decoding_status,
            source,
        })
    }

    fn advanced_with(result: ValueReadResult) -> InspectionSnapshot {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.advanced.values.insert("Value".to_string(), result);
        snapshot
    }

    #[test]
    fn identical_snapshots_are_all_unchanged() {
        let snapshot = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.entries[0].classification, Classification::Unchanged);
    }

    #[test]
    fn changed_dword_is_modified() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            2u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(2)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.modified, 1);
        assert_eq!(report.entries[0].classification, Classification::Modified);
    }

    #[test]
    fn type_only_change_is_modified() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        // Same bytes, different type id.
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            3,
            1u32.to_le_bytes().to_vec(),
            None,
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.modified, 1);
    }

    #[test]
    fn binary_payload_change_is_modified() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            3,
            vec![1, 2, 3],
            Some(RegistryValue::Binary(vec![1, 2, 3])),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            3,
            vec![1, 2, 4],
            Some(RegistryValue::Binary(vec![1, 2, 4])),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.modified, 1);
    }

    #[test]
    fn max_qword_is_compared_by_raw_bytes() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            11,
            u64::MAX.to_le_bytes().to_vec(),
            Some(RegistryValue::Qword(u64::MAX)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            11,
            u64::MAX.to_le_bytes().to_vec(),
            Some(RegistryValue::Qword(u64::MAX)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 1);
    }

    #[test]
    fn empty_default_value_name_is_supported() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "",
            1,
            vec![0, 0],
            Some(RegistryValue::String(String::new())),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "",
            1,
            vec![0, 0],
            Some(RegistryValue::String(String::new())),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.entries[0].value_name, "");
    }

    #[test]
    fn zero_length_payload_is_preserved() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            3,
            Vec::new(),
            Some(RegistryValue::Binary(Vec::new())),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            3,
            Vec::new(),
            Some(RegistryValue::Binary(Vec::new())),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 1);
    }

    #[test]
    fn unknown_type_is_preserved() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            999,
            vec![0xAA, 0xBB],
            None,
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            999,
            vec![0xAA, 0xBB],
            None,
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 1);
        match &report.entries[0].before {
            SideValue::Observed(raw) => assert_eq!(raw.raw_type_id, 999),
            _ => panic!("expected observed"),
        }
    }

    #[test]
    fn malformed_payload_compares_raw_bytes() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            1,
            vec![0x41],
            None,
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            1,
            vec![0x42],
            None,
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.modified, 1);
    }

    #[test]
    fn overlapping_domains_deduplicate_identical_observations() {
        let mut snapshot = InspectionSnapshot::default();
        let raw = success(
            RootKey::Hkcu,
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell\X",
            "V",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuBags,
        );
        // Same physical value captured under two overlapping roots.
        snapshot
            .bags
            .insert(r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags".to_string(), {
                let mut root = KeySnapshot::default();
                root.subkeys.insert(
                    r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell\X".to_string(),
                    {
                        let mut k = KeySnapshot::default();
                        k.values.insert("V".to_string(), raw.clone());
                        k
                    },
                );
                root
            });
        snapshot.bags.insert(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell".to_string(),
            {
                let mut k = KeySnapshot::default();
                k.subkeys.insert(
                    r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell\X".to_string(),
                    {
                        let mut k2 = KeySnapshot::default();
                        k2.values.insert("V".to_string(), raw.clone());
                        k2
                    },
                );
                k
            },
        );
        let report = compare(&snapshot, &snapshot);
        // One physical identity, deduplicated to a single unchanged entry.
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.entries[0].sources.len(), 1);
    }

    #[test]
    fn conflicting_duplicates_are_uncertain() {
        let mut snapshot = InspectionSnapshot::default();
        let a = success(
            RootKey::Hkcu,
            r"P\X",
            "V",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuBags,
        );
        let b = success(
            RootKey::Hkcu,
            r"P\X",
            "V",
            4,
            2u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(2)),
            ObservationSource::HkcuBags,
        );
        let mut k1 = KeySnapshot::default();
        k1.values.insert("V".to_string(), a);
        let mut k2 = KeySnapshot::default();
        k2.values.insert("V".to_string(), b);
        snapshot.bags.insert(r"P".to_string(), k1);
        snapshot.streams.insert(r"P".to_string(), k2);
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        assert_eq!(report.entries[0].classification, Classification::Uncertain);
    }

    #[test]
    fn hkcu_and_hklm_are_separate() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let mut after = InspectionSnapshot::default();
        after.advanced.values.insert(
            "Value".to_string(),
            success(
                RootKey::Hklm,
                ADVANCED,
                "Value",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HklmPolicies,
            ),
        );
        let report = compare(&before, &after);
        // Different hives => two distinct identities, each unmatched/uncertain.
        assert_eq!(report.counts.total(), 2);
        assert_eq!(report.counts.uncertain, 2);
    }

    #[test]
    fn case_insensitive_identity_matches() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "MyValue",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "MYVALUE",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.counts.unchanged, 1);
        // Original spelling from the before snapshot is preserved for display.
        assert_eq!(report.entries[0].value_name, "MyValue");
    }

    #[test]
    fn failed_read_is_uncertain_not_removed() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(ValueReadResult::Failure(ReadError::AccessDenied {
            path: ADVANCED.to_string(),
        }));
        let report = compare(&before, &after);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].reason.is_some());
    }

    #[test]
    fn explicit_value_not_found_establishes_removal() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(ValueReadResult::Failure(ReadError::ValueNotFound {
            name: "Value".to_string(),
        }));
        let report = compare(&before, &after);
        assert_eq!(report.counts.removed, 1);
    }

    #[test]
    fn explicit_value_not_found_establishes_addition() {
        let before = advanced_with(ValueReadResult::Failure(ReadError::ValueNotFound {
            name: "Value".to_string(),
        }));
        let after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.added, 1);
    }

    #[test]
    fn unmatched_without_absence_evidence_is_uncertain() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = InspectionSnapshot::default();
        let report = compare(&before, &after);
        assert_eq!(report.counts.uncertain, 1);
        assert_eq!(report.entries[0].classification, Classification::Uncertain);
    }

    #[test]
    fn metadata_only_difference_is_not_a_change() {
        let mut before = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        before.metadata.captured_at = "2020-01-01T00:00:00Z".to_string();
        before.metadata.windows_build = Some(1);

        let mut after = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        after.metadata.captured_at = "2026-11-27T00:00:00Z".to_string();
        after.metadata.windows_build = Some(2);

        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.counts.modified, 0);
    }

    #[test]
    fn output_is_deterministic_regardless_of_insertion_order() {
        let make = |order: &[(&str, u32)]| {
            let mut snapshot = InspectionSnapshot::default();
            for (name, value) in order {
                snapshot.advanced.values.insert(
                    (*name).to_string(),
                    success(
                        RootKey::Hkcu,
                        ADVANCED,
                        name,
                        4,
                        value.to_le_bytes().to_vec(),
                        Some(RegistryValue::Dword(*value)),
                        ObservationSource::HkcuAdvanced,
                    ),
                );
            }
            snapshot
        };
        let a = make(&[("B", 2), ("A", 1), ("C", 3)]);
        let b = make(&[("C", 3), ("A", 1), ("B", 2)]);
        let report = compare(&a, &b);
        let order: Vec<&str> = report
            .entries
            .iter()
            .map(|entry| entry.value_name.as_str())
            .collect();
        assert_eq!(order, vec!["A", "B", "C"]);
    }

    #[test]
    fn folder_type_values_are_normalized() {
        let mut before = InspectionSnapshot::default();
        let mut view = ViewSnapshot::default();
        view.raw_values.insert(
            "Mode".to_string(),
            success(
                RootKey::Hkcu,
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\FolderTypes\{x}\TopViews\{00000000-0000-0000-0000-000000000000}",
                "Mode",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuFolderTypes,
            ),
        );
        let mut folder = FolderTypeSnapshot::default();
        folder
            .top_views
            .insert("{00000000-0000-0000-0000-000000000000}".to_string(), view);
        before
            .hkcu_folder_types
            .types
            .insert("{x}".to_string(), folder);
        let report = compare(&before, &before);
        assert_eq!(report.counts.unchanged, 1);
    }

    #[test]
    fn partial_and_failed_status_are_reported_in_summary() {
        let before = InspectionSnapshot {
            status: InspectionStatus::Partial {
                reason: "limit".to_string(),
            },
            ..Default::default()
        };
        let after = InspectionSnapshot {
            status: InspectionStatus::Failed {
                error: "boom".to_string(),
            },
            ..Default::default()
        };
        let report = compare(&before, &after);
        assert!(matches!(
            report.before.status,
            InspectionStatus::Partial { .. }
        ));
        assert!(matches!(
            report.after.status,
            InspectionStatus::Failed { .. }
        ));
        assert!(!report.coverage_complete);
        assert!(!report.registry_view_known);
    }

    #[test]
    fn type_name_raw_id_mapping_is_stable() {
        assert_eq!(ValueTypeName::RegSz.to_raw_id(), 1);
        assert_eq!(ValueTypeName::RegQword.to_raw_id(), 11);
        assert_eq!(ValueTypeName::Other(999).to_raw_id(), 999);
    }

    // Silence unused-import warnings for types referenced only in some tests.
    #[allow(dead_code)]
    fn _use_imports() {
        let _ = SnapshotMetadata::default();
        let _ = InspectionError {
            key_path: String::new(),
            root: RootKey::Hkcu,
            operation: String::new(),
            error: String::new(),
        };
        let _ = FolderTypesSnapshot::default();
    }
}
