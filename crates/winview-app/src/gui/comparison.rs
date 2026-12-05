// winview-app/src/gui/comparison.rs
//
// Comparison job state machine and owned GUI representation of comparison results.
// The worker thread imports two snapshots, runs the pure comparison engine, and
// converts the result to an owned structure the GUI can display without borrowing
// from the snapshots. Import and comparison run off the GUI thread. Cancellation,
// retry, and stale-result rejection are supported.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use winview_core::compare::{Classification, ComparisonReport, SideValue};
use winview_core::import::import_winview_snapshot;
use winview_core::model::{RawRegistryValue, ReadError};
use winview_core::registry::keys::RootKey;
use winview_core::RegistryView;

/// Maximum bytes read per snapshot file from disk.
const MAX_READ_BYTES: u64 = 64 * 1024 * 1024;

/// Owned side's evidence for a comparison entry, cloned from the comparison
/// report so the GUI does not borrow from the underlying snapshots.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct GuiSideValue {
    pub observations: Vec<RawRegistryValue>,
    pub sources: Vec<winview_core::model::ObservationSource>,
    pub absent: bool,
    pub failures: Vec<ReadError>,
    pub contradictory: bool,
    pub unresolved: bool,
}

impl GuiSideValue {
    fn from_side<'a>(side: &SideValue<'a>) -> Self {
        GuiSideValue {
            observations: side.observations.iter().map(|r| (**r).clone()).collect(),
            sources: side.sources.clone(),
            absent: side.absent,
            failures: side.failures.iter().map(|r| (**r).clone()).collect(),
            contradictory: side.contradictory,
            unresolved: side.unresolved,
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

/// Owned comparison entry for GUI display.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct GuiComparisonEntry {
    pub root: RootKey,
    pub view: RegistryView,
    pub key_path: String,
    pub value_name: String,
    pub classification: Classification,
    pub before: GuiSideValue,
    pub after: GuiSideValue,
    pub reason: Option<String>,
}

/// Aggregate classification counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuiComparisonCounts {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub unchanged: usize,
    pub uncertain: usize,
}

impl GuiComparisonCounts {
    pub fn total(&self) -> usize {
        self.added + self.removed + self.modified + self.unchanged + self.uncertain
    }
}

/// Owned comparison report for GUI display.
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct GuiComparisonReport {
    pub before_captured_at: String,
    pub before_status: String,
    pub after_captured_at: String,
    pub after_status: String,
    pub counts: GuiComparisonCounts,
    pub registry_view_known: bool,
    pub coverage_complete: bool,
    pub incomplete: bool,
    pub limitations: Vec<String>,
    pub entries: Vec<GuiComparisonEntry>,
}

impl GuiComparisonReport {
    pub fn from_report(report: &ComparisonReport<'_>) -> Self {
        let counts = GuiComparisonCounts {
            added: report.counts.added,
            removed: report.counts.removed,
            modified: report.counts.modified,
            unchanged: report.counts.unchanged,
            uncertain: report.counts.uncertain,
        };

        let entries: Vec<GuiComparisonEntry> = report
            .entries
            .iter()
            .map(|entry| GuiComparisonEntry {
                root: entry.identity.root,
                view: entry.identity.view,
                key_path: entry.key_path.clone(),
                value_name: entry.value_name.clone(),
                classification: entry.classification,
                before: GuiSideValue::from_side(&entry.before),
                after: GuiSideValue::from_side(&entry.after),
                reason: entry.reason.clone(),
            })
            .collect();

        GuiComparisonReport {
            before_captured_at: report.before.captured_at.to_string(),
            before_status: format!("{:?}", report.before.status),
            after_captured_at: report.after.captured_at.to_string(),
            after_status: format!("{:?}", report.after.status),
            counts,
            registry_view_known: report.registry_view_known,
            coverage_complete: report.coverage_complete,
            incomplete: report.incomplete,
            limitations: report.limitations.clone(),
            entries,
        }
    }
}

/// Result of a completed comparison job.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ComparisonJobResult {
    pub report: GuiComparisonReport,
    pub before_path: PathBuf,
    pub after_path: PathBuf,
}

/// State of a comparison job.
#[derive(Default)]
pub enum ComparisonJobState {
    #[default]
    Idle,

    Loading {
        handle: JoinHandle<Result<ComparisonJobResult, String>>,
        generation: u64,
        cancel: Arc<AtomicBool>,
    },

    Finished(Box<ComparisonJobResult>),

    Error(String),
}

impl ComparisonJobState {
    pub fn kind(&self) -> ComparisonJobKind {
        match self {
            Self::Idle => ComparisonJobKind::Idle,
            Self::Loading { .. } => ComparisonJobKind::Loading,
            Self::Finished(_) => ComparisonJobKind::Finished,
            Self::Error(_) => ComparisonJobKind::Error,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading { .. })
    }

    #[allow(dead_code)]
    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// Start a new comparison job. Returns false if a job is already running.
    /// The `generation` is incremented by the caller and captured so stale
    /// results from superseded jobs are rejected on poll.
    pub fn start(&mut self, generation: u64, before_path: PathBuf, after_path: PathBuf) -> bool {
        if self.is_loading() {
            return false;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();

        let worker = thread::Builder::new()
            .name("winview-compare".into())
            .spawn(move || {
                // Step 1: read and import before snapshot
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("Comparison cancelled".to_string());
                }
                let before_bytes = read_bounded_file(&before_path, MAX_READ_BYTES)?;
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("Comparison cancelled".to_string());
                }
                let before_snapshot = import_winview_snapshot(&before_bytes)
                    .map_err(|e| e.to_string())?
                    .snapshot;

                // Step 2: read and import after snapshot
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("Comparison cancelled".to_string());
                }
                let after_bytes = read_bounded_file(&after_path, MAX_READ_BYTES)?;
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("Comparison cancelled".to_string());
                }
                let after_snapshot = import_winview_snapshot(&after_bytes)
                    .map_err(|e| e.to_string())?
                    .snapshot;

                // Step 3: compare
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("Comparison cancelled".to_string());
                }
                let report = winview_core::compare::compare(&before_snapshot, &after_snapshot);

                // Step 4: convert to owned GUI representation
                let gui_report = GuiComparisonReport::from_report(&report);

                Ok(ComparisonJobResult {
                    report: gui_report,
                    before_path,
                    after_path,
                })
            });

        match worker {
            Ok(handle) => {
                *self = Self::Loading {
                    handle,
                    generation,
                    cancel,
                };
                true
            }
            Err(error) => {
                *self = Self::Error(format!("Could not start comparison worker: {error}"));
                false
            }
        }
    }

    /// Cancel the in-flight job, if any. Returns true when cancellation was requested.
    pub fn cancel(&mut self) -> bool {
        if let Self::Loading { cancel, .. } = self {
            cancel.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    /// Poll the in-flight worker. Collects the result when finished. Stale
    /// results (from a generation older than `current_generation`) are discarded
    /// as errors.
    pub fn poll(&mut self, current_generation: u64) {
        let finished = matches!(self, Self::Loading { handle, .. } if handle.is_finished());
        if !finished {
            return;
        }

        let previous = std::mem::take(self);
        let Self::Loading {
            handle, generation, ..
        } = previous
        else {
            unreachable!("Only a completed worker may be collected");
        };

        *self = match handle.join() {
            Ok(Ok(result)) if generation == current_generation => Self::Finished(Box::new(result)),
            Ok(Ok(_)) => {
                // Stale result from a superseded job; discard.
                Self::Error("Comparison result is stale and was discarded".to_string())
            }
            Ok(Err(error)) => Self::Error(error),
            Err(_) => Self::Error("Comparison worker panicked".into()),
        };
    }

    /// Transition from Finished or Error back to Idle, allowing a new job to start.
    pub fn reset(&mut self) {
        *self = Self::Idle;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ComparisonJobKind {
    Idle,
    Loading,
    Finished,
    Error,
}

/// Read a file from disk, enforcing the byte limit while reading.
fn read_bounded_file(path: &PathBuf, limit: u64) -> Result<Vec<u8>, String> {
    use std::fs::File;
    use std::io::Read;

    let file =
        File::open(path).map_err(|e| format!("failed to open snapshot {}: {e}", path.display()))?;
    let mut reader = file.take(limit.saturating_add(1));
    let mut buffer = Vec::new();
    reader
        .read_to_end(&mut buffer)
        .map_err(|e| format!("failed to read snapshot {}: {e}", path.display()))?;
    if buffer.len() as u64 > limit {
        return Err(format!(
            "snapshot {} exceeds the maximum import size of {limit} bytes",
            path.display()
        ));
    }
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use winview_core::compare::{ComparisonCounts, ComparisonEntry};
    use winview_core::model::{
        DecodingStatus, FolderTypesSnapshot, InspectionError, KeySnapshot, ObservationSource,
        RawRegistryValue, RegistryValue, SnapshotMetadata, ValueReadResult, ViewSnapshot,
    };
    use winview_core::registry::keys::RootKey;

    use winview_core::compare::compare;
    use winview_core::model::InspectionSnapshot;

    fn dword_success(
        root: RootKey,
        path: &str,
        name: &str,
        value: u32,
        source: ObservationSource,
    ) -> ValueReadResult {
        ValueReadResult::Success(RawRegistryValue {
            key_path: path.to_string(),
            value_name: name.to_string(),
            root,
            raw_type_id: 4,
            raw_bytes: value.to_le_bytes().to_vec(),
            decoded: Some(RegistryValue::Dword(value)),
            decoding_status: DecodingStatus::Decoded,
            source,
        })
    }

    fn advanced_with(result: ValueReadResult) -> InspectionSnapshot {
        let mut snapshot = InspectionSnapshot::default();
        snapshot.advanced.values.insert("Value".to_string(), result);
        snapshot
    }

    #[test]
    fn comparison_job_starts_idle() {
        let state = ComparisonJobState::default();
        assert!(state.is_idle());
        assert!(!state.is_loading());
    }

    #[test]
    fn comparison_job_rejects_overlap() {
        let mut state = ComparisonJobState::default();

        let (release_tx, _release_rx) = mpsc::channel::<()>();

        assert!(state.start(0, PathBuf::from("before.json"), PathBuf::from("after.json")));
        assert!(state.is_loading());

        // Overlapping start must be rejected.
        assert!(!state.start(1, PathBuf::from("b2.json"), PathBuf::from("a2.json")));

        release_tx.send(()).unwrap();

        // Complete the worker manually by polling until done.
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.is_loading() {
            state.poll(0);
            assert!(Instant::now() < deadline, "comparison worker timed out");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn comparison_job_stale_result_rejected() {
        // Start generation 0 with a slow worker.
        let (release_tx, release_rx) = mpsc::channel::<()>();

        let cancel0 = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel0.clone();
        let handle0 = thread::Builder::new()
            .spawn(move || {
                release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("cancelled".to_string());
                }
                Ok(ComparisonJobResult {
                    report: GuiComparisonReport {
                        counts: GuiComparisonCounts {
                            added: 999,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    before_path: PathBuf::from("b.json"),
                    after_path: PathBuf::from("a.json"),
                })
            })
            .unwrap();

        // Manually set Loading state with generation 0.
        let mut state = ComparisonJobState::Loading {
            handle: handle0,
            generation: 0,
            cancel: cancel0,
        };

        assert!(state.is_loading());
        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.is_loading() {
            state.poll(0);
            assert!(
                Instant::now() < deadline,
                "timed out waiting for job to finish"
            );
            thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(state, ComparisonJobState::Finished(_)));

        // Now simulate a new job starting (generation 1) while the old one
        // would complete. We can't easily restart a finished handle, so we
        // test the generation mismatch path by creating a new state.
        let cancel1 = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel1.clone();
        let handle1 = thread::Builder::new()
            .spawn(move || {
                thread::sleep(Duration::from_millis(50));
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("cancelled".to_string());
                }
                Ok(ComparisonJobResult {
                    report: GuiComparisonReport {
                        counts: GuiComparisonCounts {
                            added: 1,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    before_path: PathBuf::from("b.json"),
                    after_path: PathBuf::from("a.json"),
                })
            })
            .unwrap();

        let mut state2 = ComparisonJobState::Loading {
            handle: handle1,
            generation: 1,
            cancel: cancel1,
        };

        // Poll with generation 0 (stale) - result should be rejected.
        let deadline = Instant::now() + Duration::from_secs(10);
        while state2.is_loading() {
            state2.poll(0);
            assert!(Instant::now() < deadline, "timed out waiting for stale job");
            thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(state2, ComparisonJobState::Error(_)));
    }

    #[test]
    fn comparison_job_cancel_allows_retry() {
        let (release_tx, release_rx) = mpsc::channel::<()>();

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();
        let handle = thread::Builder::new()
            .spawn(move || {
                release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                if cancel_clone.load(Ordering::Relaxed) {
                    return Err("Comparison cancelled".to_string());
                }
                Ok(ComparisonJobResult {
                    report: GuiComparisonReport::default(),
                    before_path: PathBuf::from("b.json"),
                    after_path: PathBuf::from("a.json"),
                })
            })
            .unwrap();

        let mut state = ComparisonJobState::Loading {
            handle,
            generation: 0,
            cancel,
        };

        assert!(state.cancel());
        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.is_loading() {
            state.poll(0);
            assert!(
                Instant::now() < deadline,
                "timed out waiting for cancelled job"
            );
            thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(state, ComparisonJobState::Error(_)));

        // Reset allows retry.
        state.reset();
        assert!(state.is_idle());
    }

    #[test]
    fn gui_side_value_from_side_clones_data() {
        let before = advanced_with(dword_success(
            RootKey::Hkcu,
            "Software\\Test",
            "Value",
            42,
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(dword_success(
            RootKey::Hkcu,
            "Software\\Test",
            "Value",
            43,
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        let entry = &report.entries[0];
        let gui_side = GuiSideValue::from_side(&entry.before);
        assert_eq!(gui_side.observations.len(), 1);
        assert_eq!(gui_side.observations[0].raw_type_id, 4);
        assert_eq!(gui_side.sources, vec![ObservationSource::HkcuAdvanced]);
    }

    #[test]
    fn gui_report_from_report_preserves_counts() {
        let before = advanced_with(dword_success(
            RootKey::Hkcu,
            winview_core::registry::keys::paths::ADVANCED,
            "Value",
            1,
            ObservationSource::HkcuAdvanced,
        ));
        let after = advanced_with(dword_success(
            RootKey::Hkcu,
            winview_core::registry::keys::paths::ADVANCED,
            "Value",
            2,
            ObservationSource::HkcuAdvanced,
        ));
        let report = compare(&before, &after);
        let gui = GuiComparisonReport::from_report(&report);
        assert_eq!(gui.counts.modified, 1);
        assert_eq!(gui.counts.total(), 1);
        assert_eq!(gui.entries[0].classification, Classification::Modified);
        assert!(!gui.registry_view_known);
        assert!(!gui.coverage_complete);
    }

    #[test]
    fn default_gui_report_is_empty() {
        let report = GuiComparisonReport::default();
        assert_eq!(report.counts.total(), 0);
        assert!(report.entries.is_empty());
    }

    #[test]
    fn gui_side_value_is_missing_when_empty() {
        let side = GuiSideValue {
            observations: vec![],
            sources: vec![],
            absent: false,
            failures: vec![],
            contradictory: false,
            unresolved: false,
        };
        assert!(side.is_missing());

        let side2 = GuiSideValue {
            observations: vec![],
            sources: vec![],
            absent: true,
            failures: vec![],
            contradictory: false,
            unresolved: false,
        };
        assert!(!side2.is_missing());
    }

    // Silence unused-import warnings for types used only in tests.
    #[allow(dead_code)]
    fn _use_imports() {
        let _ = InspectionSnapshot::default();
        let _ = FolderTypesSnapshot::default();
        let _ = KeySnapshot::default();
        let _ = ViewSnapshot::default();
        let _ = SnapshotMetadata::default();
        let _ = InspectionError {
            key_path: String::new(),
            root: RootKey::Hkcu,
            operation: String::new(),
            error: String::new(),
        };
        let _ = ComparisonEntry {
            identity: winview_core::compare::ValueIdentity {
                root: RootKey::Hkcu,
                view: RegistryView::Unknown,
                key_path: String::new(),
                value_name: String::new(),
            },
            key_path: String::new(),
            value_name: String::new(),
            classification: Classification::Unchanged,
            before: winview_core::compare::SideValue {
                observations: vec![],
                sources: vec![],
                absent: false,
                failures: vec![],
                contradictory: false,
                unresolved: false,
            },
            after: winview_core::compare::SideValue {
                observations: vec![],
                sources: vec![],
                absent: false,
                failures: vec![],
                contradictory: false,
                unresolved: false,
            },
            reason: None,
        };
        let _ = ComparisonCounts::default();
    }
}
