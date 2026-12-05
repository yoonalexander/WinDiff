// winview-core/src/lib.rs

pub mod compare;
pub mod envelope;
pub mod error;
pub mod import;
pub mod inspection;
pub mod model;
pub mod registry;
pub mod test_support;
pub mod windows;

pub use compare::{
    compare, Classification, ComparisonCounts, ComparisonEntry, ComparisonReport, RegistryView,
    SideValue, SnapshotSummary, ValueIdentity,
};
pub use envelope::{
    CoverageEvidence, WinDiffSnapshot, EXPLORER_PRESET_SCOPE, LEGACY_IMPORT_SCOPE,
    WINDIFF_SNAPSHOT_SCHEMA_VERSION,
};
pub use error::WinViewRsError;
pub use import::{
    import_snapshot, import_snapshot_with_limits, import_winview_snapshot,
    import_winview_snapshot_with_limits, ImportLimits, SnapshotImportError,
};
pub use model::{
    DecodingStatus, DetectionMethod, FolderTypesSnapshot, InspectionError, InspectionSnapshot,
    InspectionStatus, KeySnapshot, ObservationSource, RawRegistryValue, ReadError, RegistryValue,
    SnapshotMetadata, ValueReadResult, ViewSnapshot,
};
pub use registry::keys::{RootKey, ValueTypeName};
pub use registry::traits::{
    RegistryError, RegistryKey, RegistryReader, RegistryResult, ScopeCaptureLimits,
    ScopeCaptureResult,
};
pub use windows::features::{support_tier, FeatureCapabilities, SupportTier};
pub use windows::version::VersionInfo;
