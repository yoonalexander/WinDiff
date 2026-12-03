// winview-core/src/compare.rs
//
// Pure, deterministic comparison of two legacy `InspectionSnapshot` values.
// This module has no dependency on live registry access or the GUI. It borrows
// the input snapshots and never clones large raw payloads.
//
// Identity policy (see `normalize_name`): registry key paths and value names are
// matched ASCII-case-insensitively, which is exactly correct for the ASCII
// range and conservative for everything else. Non-ASCII characters are compared
// exactly, so names that differ only by non-ASCII case (for example `Straße`
// versus `Strasse`, or `Ä` versus `ä`) keep distinct identities and are never
// merged into a single definite modification or unchanged observation. This is
// deliberately narrower than the Win32 `RtlUpcaseUnicodeString` invariant table,
// which cannot be reproduced faithfully in a platform-neutral crate.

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

/// Maximum subkey nesting depth the comparison will walk before it reports the
/// result as incomplete. Import enforces a stricter limit (64); this guard
/// protects the public `compare` entry point when callers construct snapshots
/// directly.
pub const MAX_COMPARISON_DEPTH: usize = 256;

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
///
/// Every relevant observation is retained: successful raw payloads (deduplicated
/// only when byte-identical), validated explicit absence, and failed reads. A
/// side can therefore carry successful observations *and* conflicting absence or
/// failure evidence at the same time; such a side is classified as uncertain.
#[derive(Debug, Clone, Serialize)]
pub struct SideValue<'a> {
    /// Successful raw observations. A single entry means all successes were
    /// byte-identical; multiple entries mean they conflict.
    pub observations: Vec<&'a RawRegistryValue>,
    /// Provenance (deduplicated) of every successful observation on this side,
    /// including observations that were deduplicated above.
    pub sources: Vec<ObservationSource>,
    /// Validated `ValueNotFound` evidence for this exact value.
    pub absent: bool,
    /// Failed reads that are not evidence of absence. Retained even when
    /// successful observations are also present.
    pub failures: Vec<&'a ReadError>,
    /// A successful observation contradicted its containing snapshot context.
    pub contradictory: bool,
    /// A failed policy observation could not be attributed to a hive.
    pub unresolved: bool,
}

impl<'a> SideValue<'a> {
    fn empty() -> Self {
        SideValue {
            observations: Vec::new(),
            sources: Vec::new(),
            absent: false,
            failures: Vec::new(),
            contradictory: false,
            unresolved: false,
        }
    }

    pub fn is_missing(&self) -> bool {
        self.observations.is_empty()
            && !self.absent
            && self.failures.is_empty()
            && !self.contradictory
            && !self.unresolved
    }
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
    /// True when the walk omitted observations nested beyond
    /// [`MAX_COMPARISON_DEPTH`]; the entries and counts are then incomplete.
    pub incomplete: bool,
    pub limitations: Vec<String>,
    pub entries: Vec<ComparisonEntry<'a>>,
}

/// Normalize a registry name for case-insensitive identity matching.
///
/// Only ASCII letters are folded. This is exactly correct for the ASCII range
/// and conservative for non-ASCII names, which keep distinct identities rather
/// than being merged by a generic Unicode uppercase expansion (for example
/// `ß` expanding to `SS`, which would wrongly equate `Straße` and `Strasse`).
fn normalize_name(name: &str) -> String {
    name.to_ascii_uppercase()
}

fn names_equal(a: &str, b: &str) -> bool {
    normalize_name(a) == normalize_name(b)
}

/// Strip a leading `HKLM\` namespace prefix used by the inherited policies map.
///
/// The reader stores HKLM policy observations under a map key prefixed with
/// `HKLM\`, while the raw observation's own `key_path` has no prefix. Stripping
/// the prefix (ASCII case-insensitively) lets successful and failed observations
/// of the same physical policy share an identity. The prefix is never present on
/// legitimate HKCU/HKLM key paths, so this is a no-op elsewhere.
fn strip_hklm_prefix(path: &str) -> &str {
    const PREFIX: &str = "HKLM\\";
    match path.get(..PREFIX.len()) {
        Some(head) if head.eq_ignore_ascii_case(PREFIX) => &path[PREFIX.len()..],
        _ => path,
    }
}

/// True when `path` equals `base` or is nested under it, ASCII case-insensitively.
fn path_matches(path: &str, base: &str) -> bool {
    if names_equal(path, base) {
        return true;
    }
    let with_sep = format!("{base}\\");
    matches!(
        path.get(..with_sep.len()),
        Some(head) if head.eq_ignore_ascii_case(&with_sep)
    )
}

#[derive(Default)]
struct Collected<'a> {
    successes: Vec<&'a RawRegistryValue>,
    absences: usize,
    failures: Vec<&'a ReadError>,
    contradictory: bool,
    unresolved: bool,
    display_key_path: String,
    display_value_name: String,
}

type SideIndex<'a> = BTreeMap<ValueIdentity, Collected<'a>>;

/// Infer the hive for a failed `policies` observation from its map-key path.
///
/// Returns `None` for unrecognized or ambiguous paths so the caller never
/// invents a hive. Recognizes the supported policy trees ASCII
/// case-insensitively, including the `HKLM\`-prefixed HKLM tree.
fn infer_policies_root(path: &str) -> Option<RootKey> {
    let stripped = strip_hklm_prefix(path);
    if stripped.len() != path.len() {
        // Had an `HKLM\` prefix: HKLM only for the known Explorer policies tree.
        return if path_matches(stripped, EXPLORER_POLICIES) {
            Some(RootKey::Hklm)
        } else {
            None
        };
    }
    if path_matches(stripped, EXPLORER_POLICIES)
        || path_matches(stripped, USER_EXPLORER_POLICIES)
        || path_matches(stripped, USER_COMDLG_PLACESBAR)
    {
        Some(RootKey::Hkcu)
    } else {
        None
    }
}

/// Validate a successful observation against its containing snapshot context.
///
/// A structurally contradictory observation (wrong value name, key path, or —
/// for known-root domains — hive) is reported as uncertain rather than silently
/// accepted. Overlapping captures and legacy display differences that normalize
/// to the same identity are accepted.
fn success_matches_context(
    raw: &RawRegistryValue,
    context_root: Option<RootKey>,
    context_path: &str,
    slot_value_name: &str,
) -> bool {
    if !names_equal(&raw.value_name, slot_value_name) {
        return false;
    }
    if !names_equal(&raw.key_path, strip_hklm_prefix(context_path)) {
        return false;
    }
    if let Some(root) = context_root {
        if raw.root != root {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn record_value<'a>(
    index: &mut SideIndex<'a>,
    context_root: Option<RootKey>,
    context_path: &str,
    slot_value_name: &str,
    result: &'a ValueReadResult,
) {
    match result {
        ValueReadResult::Success(raw) => {
            let identity = ValueIdentity {
                root: raw.root,
                view: RegistryView::Unknown,
                key_path: normalize_name(strip_hklm_prefix(&raw.key_path)),
                value_name: normalize_name(&raw.value_name),
            };
            let entry = index.entry(identity).or_default();
            entry.display_key_path = raw.key_path.clone();
            entry.display_value_name = raw.value_name.clone();
            if success_matches_context(raw, context_root, context_path, slot_value_name) {
                entry.successes.push(raw);
            } else {
                // Retain the payload as evidence but never treat it as definite.
                entry.contradictory = true;
                entry.successes.push(raw);
            }
        }
        ValueReadResult::Failure(error) => {
            let (root, unresolved) = failure_root(context_root, context_path);
            let identity = ValueIdentity {
                root,
                view: RegistryView::Unknown,
                key_path: normalize_name(strip_hklm_prefix(context_path)),
                value_name: normalize_name(slot_value_name),
            };
            let entry = index.entry(identity).or_default();
            entry.display_key_path = context_path.to_string();
            entry.display_value_name = slot_value_name.to_string();
            match error {
                ReadError::ValueNotFound { name }
                    if !unresolved && names_equal(name, slot_value_name) =>
                {
                    entry.absences += 1;
                }
                _ => {
                    // A mismatched or unresolved ValueNotFound is not absence
                    // evidence; keep it as a failure so it stays uncertain.
                    if unresolved {
                        entry.unresolved = true;
                    }
                    entry.failures.push(error);
                }
            }
        }
    }
}

/// Resolve the hive for a failed observation. `None` context root means the
/// mixed policies domain, where the hive is inferred from the path; an
/// unrecognized path yields a placeholder hive plus `unresolved = true` so the
/// observation is preserved as uncertainty and never produces a definite result.
fn failure_root(context_root: Option<RootKey>, context_path: &str) -> (RootKey, bool) {
    match context_root {
        Some(root) => (root, false),
        None => match infer_policies_root(context_path) {
            Some(root) => (root, false),
            None => (RootKey::Hkcu, true),
        },
    }
}

/// Walk a key snapshot, returning `false` if nesting exceeded the depth limit.
fn walk_key_snapshot<'a>(
    index: &mut SideIndex<'a>,
    snapshot: &'a KeySnapshot,
    root: Option<RootKey>,
    path: &str,
    depth: usize,
) -> bool {
    if depth > MAX_COMPARISON_DEPTH {
        return false;
    }
    for (value_name, result) in &snapshot.values {
        record_value(index, root, path, value_name, result);
    }
    let mut complete = true;
    for (child_path, child) in &snapshot.subkeys {
        if !walk_key_snapshot(index, child, root, child_path, depth + 1) {
            complete = false;
        }
    }
    complete
}

fn walk_folder_types<'a>(
    index: &mut SideIndex<'a>,
    root: RootKey,
    folder_types: &'a crate::model::FolderTypesSnapshot,
) -> bool {
    for (guid, folder_type) in &folder_types.types {
        for (view_guid, view) in &folder_type.top_views {
            let context_path = format!(r"{}\{}\TopViews\{}", HKCU_FOLDER_TYPES, guid, view_guid);
            for (value_name, result) in &view.raw_values {
                record_value(index, Some(root), &context_path, value_name, result);
            }
        }
    }
    true
}

fn index_side(snapshot: &InspectionSnapshot) -> (SideIndex<'_>, bool) {
    let mut index = SideIndex::default();

    let mut complete = walk_folder_types(&mut index, RootKey::Hkcu, &snapshot.hkcu_folder_types);
    complete &= walk_folder_types(&mut index, RootKey::Hklm, &snapshot.hklm_folder_types);

    for (path, key) in &snapshot.bags {
        complete &= walk_key_snapshot(&mut index, key, Some(RootKey::Hkcu), path, 0);
    }
    for (path, key) in &snapshot.streams {
        complete &= walk_key_snapshot(&mut index, key, Some(RootKey::Hkcu), path, 0);
    }
    for (path, key) in &snapshot.clsid {
        complete &= walk_key_snapshot(&mut index, key, Some(RootKey::Hkcu), path, 0);
    }
    complete &= walk_key_snapshot(
        &mut index,
        &snapshot.advanced,
        Some(RootKey::Hkcu),
        ADVANCED,
        0,
    );
    for (path, key) in &snapshot.policies {
        complete &= walk_key_snapshot(&mut index, key, None, path, 0);
    }

    (index, complete)
}

fn resolve<'a>(collected: Option<&Collected<'a>>) -> SideValue<'a> {
    let Some(collected) = collected else {
        return SideValue::empty();
    };

    // Deduplicate byte-identical successes into one observation, but keep the
    // provenance of every success in `sources`.
    let mut observations: Vec<&'a RawRegistryValue> = Vec::new();
    if !collected.successes.is_empty() {
        let first = collected.successes[0];
        let all_identical = collected
            .successes
            .iter()
            .all(|raw| raw.raw_type_id == first.raw_type_id && raw.raw_bytes == first.raw_bytes);
        if all_identical {
            observations.push(first);
        } else {
            observations = collected.successes.clone();
        }
    }

    let mut sources: Vec<ObservationSource> =
        collected.successes.iter().map(|raw| raw.source).collect();
    sources.sort_by_key(|source| format!("{source:?}"));
    sources.dedup();

    SideValue {
        observations,
        sources,
        absent: collected.absences > 0,
        failures: collected.failures.clone(),
        contradictory: collected.contradictory,
        unresolved: collected.unresolved,
    }
}

/// Classification-relevant summary of one side's evidence.
enum Evidence<'a> {
    Missing,
    Absent,
    Failed,
    Observed(&'a RawRegistryValue),
    Conflict,
}

fn evidence<'a>(side: &SideValue<'a>) -> Evidence<'a> {
    let has_obs = !side.observations.is_empty();
    let has_absent = side.absent;
    let has_fail = !side.failures.is_empty();

    if side.contradictory
        || side.unresolved
        || side.observations.len() > 1
        || (has_obs && (has_absent || has_fail))
        || (has_absent && has_fail)
    {
        return Evidence::Conflict;
    }
    if has_obs {
        return Evidence::Observed(side.observations[0]);
    }
    if has_absent {
        return Evidence::Absent;
    }
    if has_fail {
        return Evidence::Failed;
    }
    Evidence::Missing
}

fn classify(before: &SideValue<'_>, after: &SideValue<'_>) -> (Classification, Option<String>) {
    use Classification::*;
    use Evidence::*;

    match (evidence(before), evidence(after)) {
        (Observed(b), Observed(a)) => {
            if b.raw_type_id == a.raw_type_id && b.raw_bytes == a.raw_bytes {
                (Unchanged, None)
            } else {
                (Modified, None)
            }
        }
        (Observed(_), Absent) => (Removed, None),
        (Absent, Observed(_)) => (Added, None),
        (Absent, Absent) => (
            Uncertain,
            Some(
                "value is explicitly absent in both snapshots (ValueNotFound); absence is not a \
                 captured value and is not counted as unchanged"
                    .to_string(),
            ),
        ),
        (Observed(_), Missing) => (
            Uncertain,
            Some(
                "after snapshot has no observation for this value; absence is not established \
                 (legacy snapshots do not prove complete coverage)"
                    .to_string(),
            ),
        ),
        (Missing, Observed(_)) => (
            Uncertain,
            Some(
                "before snapshot has no observation for this value; absence is not established \
                 (legacy snapshots do not prove complete coverage)"
                    .to_string(),
            ),
        ),
        (Observed(_), Failed) => (
            Uncertain,
            Some("after read failed and is not evidence of change".to_string()),
        ),
        (Failed, Observed(_)) => (
            Uncertain,
            Some("before read failed and is not evidence of change".to_string()),
        ),
        (Conflict, _) | (_, Conflict) => (
            Uncertain,
            Some("conflicting or contradictory evidence for this identity".to_string()),
        ),
        (Failed, Failed) => (
            Uncertain,
            Some("both sides failed to read this value".to_string()),
        ),
        (Absent, Failed) | (Failed, Absent) => (
            Uncertain,
            Some("one side failed to read this value; absence is not established".to_string()),
        ),
        (Missing, Missing) => (Uncertain, Some("no observation on either side".to_string())),
        (Missing, Absent) | (Absent, Missing) => (
            Uncertain,
            Some("absence is evidenced on only one side".to_string()),
        ),
        (Missing, Failed) | (Failed, Missing) => (
            Uncertain,
            Some("read failed on only one side; no observation on the other".to_string()),
        ),
    }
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
        "Names are matched ASCII case-insensitively; non-ASCII names that differ only by case \
         keep distinct identities and are reported as uncertain rather than merged."
            .to_string(),
    ]
}

/// Compare two snapshots and produce a deterministic report.
pub fn compare<'a>(
    before: &'a InspectionSnapshot,
    after: &'a InspectionSnapshot,
) -> ComparisonReport<'a> {
    let (before_index, before_complete) = index_side(before);
    let (after_index, after_complete) = index_side(after);

    let mut identities: BTreeSet<ValueIdentity> = BTreeSet::new();
    identities.extend(before_index.keys().cloned());
    identities.extend(after_index.keys().cloned());

    let mut counts = ComparisonCounts::default();
    let mut entries = Vec::with_capacity(identities.len());

    for identity in identities {
        let before_collected = before_index.get(&identity);
        let after_collected = after_index.get(&identity);

        let before_side = resolve(before_collected);
        let after_side = resolve(after_collected);

        let (classification, reason) = classify(&before_side, &after_side);

        match classification {
            Classification::Added => counts.added += 1,
            Classification::Removed => counts.removed += 1,
            Classification::Modified => counts.modified += 1,
            Classification::Unchanged => counts.unchanged += 1,
            Classification::Uncertain => counts.uncertain += 1,
        }

        let (key_path, value_name) = display_from(before_collected, after_collected, &identity);

        entries.push(ComparisonEntry {
            identity,
            key_path,
            value_name,
            classification,
            before: before_side,
            after: after_side,
            reason,
        });
    }

    let incomplete = !before_complete || !after_complete;
    let mut limitations = legacy_limitations();
    if incomplete {
        limitations.push(
            "Comparison omitted observations nested deeper than the supported depth limit \
             (256); entries and counts are incomplete."
                .to_string(),
        );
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
        incomplete,
        limitations,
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
        advanced_with_key("Value", result)
    }

    fn advanced_with_key(key: &str, result: ValueReadResult) -> InspectionSnapshot {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.advanced.values.insert(key.to_string(), result);
        snapshot
    }

    fn dword(value: u32) -> ValueReadResult {
        success(
            RootKey::Hkcu,
            ADVANCED,
            "Value",
            4,
            value.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(value)),
            ObservationSource::HkcuAdvanced,
        )
    }

    #[test]
    fn identical_snapshots_are_all_unchanged() {
        let snapshot = advanced_with(dword(1));
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.entries[0].classification, Classification::Unchanged);
        assert!(!report.incomplete);
    }

    #[test]
    fn changed_dword_is_modified() {
        let before = advanced_with(dword(1));
        let after = advanced_with(dword(2));
        let report = compare(&before, &after);
        assert_eq!(report.counts.modified, 1);
        assert_eq!(report.entries[0].classification, Classification::Modified);
    }

    #[test]
    fn type_only_change_is_modified() {
        let before = advanced_with(dword(1));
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
        let before = advanced_with_key(
            "",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "",
                1,
                vec![0, 0],
                Some(RegistryValue::String(String::new())),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let after = advanced_with_key(
            "",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "",
                1,
                vec![0, 0],
                Some(RegistryValue::String(String::new())),
                ObservationSource::HkcuAdvanced,
            ),
        );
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
        assert_eq!(report.entries[0].before.observations[0].raw_type_id, 999);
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
        let leaf = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell\X";
        let raw = success(
            RootKey::Hkcu,
            leaf,
            "V",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuBags,
        );
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags".to_string(),
            {
                let mut root = KeySnapshot::default();
                root.subkeys.insert(leaf.to_string(), {
                    let mut k = KeySnapshot::default();
                    k.values.insert("V".to_string(), raw.clone());
                    k
                });
                root
            },
        );
        snapshot.bags.insert(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell".to_string(),
            {
                let mut k = KeySnapshot::default();
                k.subkeys.insert(leaf.to_string(), {
                    let mut k2 = KeySnapshot::default();
                    k2.values.insert("V".to_string(), raw.clone());
                    k2
                });
                k
            },
        );
        let report = compare(&snapshot, &snapshot);
        // One physical identity, deduplicated to a single unchanged entry.
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.entries[0].before.observations.len(), 1);
        // Provenance from both overlapping roots is retained.
        assert_eq!(report.entries[0].before.sources.len(), 1);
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
        let before = advanced_with(dword(1));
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
        let before = advanced_with_key(
            "MyValue",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "MyValue",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let after = advanced_with_key(
            "MYVALUE",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "MYVALUE",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let report = compare(&before, &after);
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.counts.unchanged, 1);
        // Original spelling from the before snapshot is preserved for display.
        assert_eq!(report.entries[0].value_name, "MyValue");
    }

    #[test]
    fn failed_read_is_uncertain_not_removed() {
        let before = advanced_with(dword(1));
        let after = advanced_with(ValueReadResult::Failure(ReadError::AccessDenied {
            path: ADVANCED.to_string(),
        }));
        let report = compare(&before, &after);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].reason.is_some());
    }

    #[test]
    fn explicit_value_not_found_establishes_removal() {
        let before = advanced_with(dword(1));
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
        let after = advanced_with(dword(1));
        let report = compare(&before, &after);
        assert_eq!(report.counts.added, 1);
    }

    #[test]
    fn unmatched_without_absence_evidence_is_uncertain() {
        let before = advanced_with(dword(1));
        let after = InspectionSnapshot::default();
        let report = compare(&before, &after);
        assert_eq!(report.counts.uncertain, 1);
        assert_eq!(report.entries[0].classification, Classification::Uncertain);
    }

    #[test]
    fn metadata_only_difference_is_not_a_change() {
        let mut before = advanced_with(dword(1));
        before.metadata.captured_at = "2020-01-01T00:00:00Z".to_string();
        before.metadata.windows_build = Some(1);

        let mut after = advanced_with(dword(1));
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

    // ---- Finding 1: Windows-compatible identity policy ----

    #[test]
    fn non_ascii_case_expansion_does_not_merge_value_names() {
        // `Straße` and `Strasse` are distinct Windows names; Unicode uppercase
        // would wrongly collapse both to `STRASSE`.
        let before = advanced_with_key(
            "Straße",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "Straße",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let after = advanced_with_key(
            "Strasse",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "Strasse",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let report = compare(&before, &after);
        // Two distinct identities, each unmatched => uncertain, never modified.
        assert_eq!(report.counts.total(), 2);
        assert_eq!(report.counts.uncertain, 2);
        assert_eq!(report.counts.modified, 0);
        assert_eq!(report.counts.unchanged, 0);
    }

    #[test]
    fn identical_non_ascii_names_are_unchanged() {
        let before = advanced_with_key(
            "Straße",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "Straße",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let after = advanced_with_key(
            "Straße",
            success(
                RootKey::Hkcu,
                ADVANCED,
                "Straße",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.entries[0].value_name, "Straße");
    }

    #[test]
    fn non_ascii_case_difference_in_key_path_is_not_merged() {
        let before = advanced_with(success(
            RootKey::Hkcu,
            r"Software\Straße",
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(success(
            RootKey::Hkcu,
            r"Software\Strasse",
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        assert_eq!(report.counts.total(), 2);
        assert_eq!(report.counts.uncertain, 2);
    }

    #[test]
    fn within_snapshot_non_ascii_collision_keeps_distinct_identities() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.advanced.values.insert(
            "Straße".to_string(),
            success(
                RootKey::Hkcu,
                ADVANCED,
                "Straße",
                4,
                1u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(1)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        snapshot.advanced.values.insert(
            "Strasse".to_string(),
            success(
                RootKey::Hkcu,
                ADVANCED,
                "Strasse",
                4,
                2u32.to_le_bytes().to_vec(),
                Some(RegistryValue::Dword(2)),
                ObservationSource::HkcuAdvanced,
            ),
        );
        let report = compare(&snapshot, &snapshot);
        // Two distinct physical values, each unchanged on both sides.
        assert_eq!(report.counts.total(), 2);
        assert_eq!(report.counts.unchanged, 2);
        assert_eq!(report.counts.uncertain, 0);
    }

    // ---- Finding 2: absence evidence and context consistency ----

    #[test]
    fn value_not_found_with_mismatched_name_is_not_absence() {
        let before = advanced_with(dword(1));
        // Error names a different value than the slot it is stored under.
        let after = advanced_with(ValueReadResult::Failure(ReadError::ValueNotFound {
            name: "Other".to_string(),
        }));
        let report = compare(&before, &after);
        // Must not establish removal.
        assert_eq!(report.counts.removed, 0);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].reason.is_some());
    }

    #[test]
    fn success_with_mismatched_value_name_is_uncertain() {
        let snapshot = advanced_with(success(
            RootKey::Hkcu,
            ADVANCED,
            "Different",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].before.contradictory);
    }

    #[test]
    fn success_with_mismatched_root_is_uncertain() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hklm,
                    r"P",
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HkcuBags,
                ),
            );
            k
        });
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].before.contradictory);
    }

    #[test]
    fn success_with_mismatched_key_path_is_uncertain() {
        let snapshot = advanced_with(success(
            RootKey::Hkcu,
            r"Software\Other",
            "Value",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].before.contradictory);
    }

    #[test]
    fn valid_legacy_policies_success_is_not_contradictory() {
        // HKLM policy success stored under an unprefixed map key (legacy shape).
        let mut snapshot = InspectionSnapshot::default();
        snapshot.policies.insert(EXPLORER_POLICIES.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "PolicyValue".to_string(),
                success(
                    RootKey::Hklm,
                    EXPLORER_POLICIES,
                    "PolicyValue",
                    4,
                    3u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(3)),
                    ObservationSource::HklmPolicies,
                ),
            );
            k
        });
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.unchanged, 1);
        assert!(!report.entries[0].before.contradictory);
    }

    // ---- Finding 3: policy hive inference ----

    #[test]
    fn hklm_prefixed_policy_failure_infers_hklm() {
        let hklm_key = format!(r"HKLM\{EXPLORER_POLICIES}");
        let mut before = InspectionSnapshot::default();
        before.policies.insert(hklm_key.clone(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hklm,
                    EXPLORER_POLICIES,
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HklmPolicies,
                ),
            );
            k
        });
        let mut after = InspectionSnapshot::default();
        after.policies.insert(hklm_key, {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::ValueNotFound {
                    name: "V".to_string(),
                }),
            );
            k
        });
        let report = compare(&before, &after);
        assert_eq!(report.counts.removed, 1);
        assert_eq!(report.entries[0].identity.root, RootKey::Hklm);
    }

    #[test]
    fn hkcu_policy_failure_infers_hkcu() {
        let mut before = InspectionSnapshot::default();
        before.policies.insert(EXPLORER_POLICIES.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hkcu,
                    EXPLORER_POLICIES,
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HkcuPolicies,
                ),
            );
            k
        });
        let mut after = InspectionSnapshot::default();
        after.policies.insert(EXPLORER_POLICIES.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::ValueNotFound {
                    name: "V".to_string(),
                }),
            );
            k
        });
        let report = compare(&before, &after);
        assert_eq!(report.counts.removed, 1);
        assert_eq!(report.entries[0].identity.root, RootKey::Hkcu);
    }

    #[test]
    fn differently_capitalized_policy_path_infers_hkcu() {
        let upper = "SOFTWARE\\POLICIES\\MICROSOFT\\WINDOWS\\EXPLORER";
        let mut before = InspectionSnapshot::default();
        before.policies.insert(upper.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hkcu,
                    EXPLORER_POLICIES,
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HkcuPolicies,
                ),
            );
            k
        });
        let mut after = InspectionSnapshot::default();
        after.policies.insert(upper.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::ValueNotFound {
                    name: "V".to_string(),
                }),
            );
            k
        });
        let report = compare(&before, &after);
        assert_eq!(report.counts.removed, 1);
        assert_eq!(report.entries[0].identity.root, RootKey::Hkcu);
    }

    #[test]
    fn unknown_policy_failure_is_uncertain_and_invents_no_hive() {
        let unknown = r"Software\Custom\UnknownPolicy";
        let mut before = InspectionSnapshot::default();
        before.policies.insert(unknown.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hkcu,
                    unknown,
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HkcuPolicies,
                ),
            );
            k
        });
        let mut after = InspectionSnapshot::default();
        after.policies.insert(unknown.to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::ValueNotFound {
                    name: "V".to_string(),
                }),
            );
            k
        });
        let report = compare(&before, &after);
        // The unrecognized failed path must not establish removal.
        assert_eq!(report.counts.removed, 0);
        assert_eq!(report.counts.uncertain, 1);
        assert!(report.entries[0].after.unresolved);
    }

    // ---- Finding 4: complete evidence ----

    #[test]
    fn identical_observations_from_distinct_sources_preserve_provenance() {
        let path = r"P\X";
        let raw = success(
            RootKey::Hkcu,
            path,
            "V",
            4,
            1u32.to_le_bytes().to_vec(),
            Some(RegistryValue::Dword(1)),
            ObservationSource::HkcuBags,
        );
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.subkeys.insert(path.to_string(), {
                let mut c = KeySnapshot::default();
                c.values.insert("V".to_string(), raw.clone());
                c
            });
            k
        });
        // Same physical value, identical bytes, different observation source.
        snapshot.streams.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.subkeys.insert(path.to_string(), {
                let mut c = KeySnapshot::default();
                c.values.insert(
                    "V".to_string(),
                    success(
                        RootKey::Hkcu,
                        path,
                        "V",
                        4,
                        1u32.to_le_bytes().to_vec(),
                        Some(RegistryValue::Dword(1)),
                        ObservationSource::HkcuStreams,
                    ),
                );
                c
            });
            k
        });
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.total(), 1);
        assert_eq!(report.counts.unchanged, 1);
        assert_eq!(report.entries[0].before.observations.len(), 1);
        assert_eq!(report.entries[0].before.sources.len(), 2);
    }

    #[test]
    fn success_conflicting_with_absence_is_uncertain_and_retains_both() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hkcu,
                    r"P",
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HkcuBags,
                ),
            );
            k
        });
        snapshot.streams.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::ValueNotFound {
                    name: "V".to_string(),
                }),
            );
            k
        });
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        let side = &report.entries[0].before;
        assert_eq!(side.observations.len(), 1);
        assert!(side.absent);
    }

    #[test]
    fn success_conflicting_with_failure_is_uncertain_and_retains_both() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                success(
                    RootKey::Hkcu,
                    r"P",
                    "V",
                    4,
                    1u32.to_le_bytes().to_vec(),
                    Some(RegistryValue::Dword(1)),
                    ObservationSource::HkcuBags,
                ),
            );
            k
        });
        snapshot.streams.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::AccessDenied {
                    path: r"P".to_string(),
                }),
            );
            k
        });
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        let side = &report.entries[0].before;
        assert_eq!(side.observations.len(), 1);
        assert_eq!(side.failures.len(), 1);
    }

    #[test]
    fn multiple_different_failures_are_retained() {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.bags.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::AccessDenied {
                    path: r"P".to_string(),
                }),
            );
            k
        });
        snapshot.streams.insert(r"P".to_string(), {
            let mut k = KeySnapshot::default();
            k.values.insert(
                "V".to_string(),
                ValueReadResult::Failure(ReadError::Other("boom".to_string())),
            );
            k
        });
        let report = compare(&snapshot, &snapshot);
        assert_eq!(report.counts.uncertain, 1);
        assert_eq!(report.entries[0].before.failures.len(), 2);
    }

    // ---- Finding 6: unchanged accounting ----

    #[test]
    fn absent_in_both_is_not_counted_as_unchanged() {
        let before = advanced_with(ValueReadResult::Failure(ReadError::ValueNotFound {
            name: "Value".to_string(),
        }));
        let after = advanced_with(ValueReadResult::Failure(ReadError::ValueNotFound {
            name: "Value".to_string(),
        }));
        let report = compare(&before, &after);
        assert_eq!(report.counts.unchanged, 0);
        assert_eq!(report.counts.uncertain, 1);
        // Aggregate counts stay consistent with the reported entries.
        assert_eq!(report.counts.total(), report.entries.len());
    }

    // ---- Finding 8: no silent truncation ----

    #[test]
    fn deep_nesting_marks_report_incomplete() {
        fn nest(depth: usize) -> KeySnapshot {
            let mut key = KeySnapshot::default();
            if depth == 0 {
                key.values.insert(
                    "V".to_string(),
                    success(
                        RootKey::Hkcu,
                        r"P",
                        "V",
                        4,
                        1u32.to_le_bytes().to_vec(),
                        Some(RegistryValue::Dword(1)),
                        ObservationSource::HkcuBags,
                    ),
                );
            } else {
                key.subkeys.insert(format!(r"P\K{depth}"), nest(depth - 1));
            }
            key
        }
        let mut snapshot = InspectionSnapshot::default();
        snapshot
            .bags
            .insert(r"P".to_string(), nest(MAX_COMPARISON_DEPTH + 10));
        let report = compare(&snapshot, &snapshot);
        assert!(report.incomplete);
        assert!(report
            .limitations
            .iter()
            .any(|limitation| limitation.contains("depth limit")));
    }

    #[test]
    fn normal_depth_is_not_incomplete() {
        let snapshot = advanced_with(dword(1));
        let report = compare(&snapshot, &snapshot);
        assert!(!report.incomplete);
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
