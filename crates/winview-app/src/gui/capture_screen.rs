// winview-app/src/gui/capture_screen.rs
//
// Direct before/after capture screen. Provides two independent capture slots
// (Before and After), each with its own job state, destination path, cancel
// token and generation. Capture runs the read-only Explorer preset engine off
// the GUI thread, wraps the result in a versioned WinDiff snapshot envelope and
// saves it with overwrite prevention. A failed or cancelled attempt preserves
// the previously saved snapshot and destination path.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui;

use super::style::{helpers, ThemeColors};
use winview_core::envelope::CoverageEvidence;

/// Owned result of a completed capture, used to render status without borrowing
/// the live registry snapshot.
#[derive(Debug, Clone)]
pub struct CaptureOutcome {
    pub path: PathBuf,
    pub captured_at: String,
    pub status: String,
    pub error_count: usize,
    pub coverage: CoverageEvidence,
}

/// State of a single capture slot's job.
#[derive(Default)]
pub enum CaptureJobState {
    #[default]
    Idle,

    Loading {
        handle: JoinHandle<Result<CaptureOutcome, String>>,
        generation: u64,
        cancel: Arc<AtomicBool>,
    },

    Finished(CaptureOutcome),

    Error(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CaptureJobKind {
    Idle,
    Loading,
    Finished,
    Error,
}

impl CaptureJobState {
    pub fn kind(&self) -> CaptureJobKind {
        match self {
            Self::Idle => CaptureJobKind::Idle,
            Self::Loading { .. } => CaptureJobKind::Loading,
            Self::Finished(_) => CaptureJobKind::Finished,
            Self::Error(_) => CaptureJobKind::Error,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading { .. })
    }

    /// Start a real capture job writing to `destination`. Returns false if a job
    /// is already running.
    pub fn start(&mut self, generation: u64, destination: PathBuf) -> bool {
        if self.is_loading() {
            return false;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();

        self.start_with(generation, cancel, move || {
            capture_to_file(&destination, &cancel_clone)
        })
    }

    /// Start a job with an injected worker. Used by tests to avoid touching the
    /// live registry.
    fn start_with(
        &mut self,
        generation: u64,
        cancel: Arc<AtomicBool>,
        worker: impl FnOnce() -> Result<CaptureOutcome, String> + Send + 'static,
    ) -> bool {
        if self.is_loading() {
            return false;
        }

        let handle = thread::Builder::new()
            .name("winview-capture".into())
            .spawn(worker);

        match handle {
            Ok(handle) => {
                *self = Self::Loading {
                    handle,
                    generation,
                    cancel,
                };
                true
            }
            Err(error) => {
                *self = Self::Error(format!("Could not start capture worker: {error}"));
                false
            }
        }
    }

    /// Request cancellation of the in-flight job. Cancellation takes effect
    /// before the file write; a blocked OS capture call is not interrupted.
    pub fn cancel(&mut self) -> bool {
        if let Self::Loading { cancel, .. } = self {
            cancel.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    /// Poll the in-flight worker. Stale results (from a superseded generation)
    /// are discarded as errors.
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
            Ok(Ok(outcome)) if generation == current_generation => Self::Finished(outcome),
            Ok(Ok(_)) => Self::Error("Capture result is stale and was discarded".to_string()),
            Ok(Err(error)) => Self::Error(error),
            Err(_) => Self::Error("Capture worker panicked".into()),
        };
    }

    /// Transition back to Idle so a new job can start.
    pub fn reset(&mut self) {
        *self = Self::Idle;
    }
}

/// Run the read-only capture and save it, honouring cancellation before the
/// write so an existing destination file is preserved on a cancelled attempt.
fn capture_to_file(destination: &Path, cancel: &AtomicBool) -> Result<CaptureOutcome, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Capture cancelled".to_string());
    }

    let envelope = crate::cli::capture::capture_envelope().map_err(|error| format!("{error:#}"))?;

    // Do not write if cancellation arrived while the (uninterruptible) capture
    // was running; the previous file, if any, is left untouched.
    if cancel.load(Ordering::Relaxed) {
        return Err("Capture cancelled".to_string());
    }

    crate::cli::capture::write_envelope(&envelope, destination)
        .map_err(|error| format!("{error:#}"))?;

    Ok(CaptureOutcome {
        path: destination.to_path_buf(),
        captured_at: envelope.captured_at,
        status: format!("{:?}", envelope.snapshot.status),
        error_count: envelope.coverage.error_count,
        coverage: envelope.coverage,
    })
}

/// A single capture slot: destination path, job state, generation and the last
/// successfully saved outcome (preserved across failed or cancelled attempts).
#[derive(Default)]
struct CaptureSlot {
    destination: String,
    job: CaptureJobState,
    generation: u64,
    last_saved: Option<CaptureOutcome>,
}

impl CaptureSlot {
    fn is_loading(&self) -> bool {
        self.job.is_loading()
    }

    fn start(&mut self) {
        if self.job.is_loading() {
            return;
        }

        let destination = PathBuf::from(self.destination.trim());
        if destination.as_os_str().is_empty() {
            return;
        }

        self.generation += 1;
        let generation = self.generation;
        self.job.start(generation, destination);
    }

    fn cancel(&mut self) -> bool {
        self.job.cancel()
    }

    fn poll(&mut self) {
        let generation = self.generation;
        self.job.poll(generation);

        if let CaptureJobState::Finished(outcome) = &self.job {
            // Only a successful capture replaces the preserved snapshot.
            self.last_saved = Some(outcome.clone());
        }
    }

    fn reset(&mut self) {
        self.job.reset();
        self.generation += 1;
    }

    fn show(&mut self, ui: &mut egui::Ui, title: &str, colors: &ThemeColors) {
        egui::Frame::new()
            .fill(colors.panel_background)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                helpers::section_heading(ui, title);

                let loading = self.job.is_loading();

                ui.add_enabled(
                    !loading,
                    egui::TextEdit::singleline(&mut self.destination)
                        .desired_width(f32::INFINITY)
                        .hint_text("C:\\Users\\YourName\\Documents\\windiff-before.json"),
                );

                ui.add_space(8.0);

                let has_path = !self.destination.trim().is_empty();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!loading && has_path, helpers::primary_button("Capture"))
                        .clicked()
                    {
                        self.start();
                    }

                    ui.add_space(8.0);

                    if ui
                        .add_enabled(loading, egui::Button::new("Cancel"))
                        .clicked()
                    {
                        self.cancel();
                    }

                    ui.add_space(8.0);

                    if ui
                        .add_enabled(!loading, egui::Button::new("Clear"))
                        .clicked()
                    {
                        self.reset();
                    }
                });

                ui.add_space(8.0);
                self.show_status(ui, colors);
            });
    }

    fn show_status(&self, ui: &mut egui::Ui, colors: &ThemeColors) {
        match &self.job {
            CaptureJobState::Idle => {
                ui.label(
                    egui::RichText::new(
                        "Enter a destination path and click Capture. \
                         Existing files are never overwritten.",
                    )
                    .size(12.0)
                    .color(colors.text_secondary),
                );
            }
            CaptureJobState::Loading { .. } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Capturing read-only snapshot...")
                            .size(12.0)
                            .color(colors.text_secondary),
                    );
                });
            }
            CaptureJobState::Finished(outcome) => {
                self.show_outcome(ui, outcome, colors);
            }
            CaptureJobState::Error(error) => {
                ui.label(
                    egui::RichText::new(format!("Capture failed: {error}"))
                        .size(12.0)
                        .color(colors.error),
                );
                if let Some(saved) = &self.last_saved {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Previous snapshot preserved: {}",
                            saved.path.display()
                        ))
                        .size(11.0)
                        .color(colors.text_secondary),
                    );
                }
            }
        }
    }

    fn show_outcome(&self, ui: &mut egui::Ui, outcome: &CaptureOutcome, colors: &ThemeColors) {
        ui.label(
            egui::RichText::new(format!("Saved: {}", outcome.path.display()))
                .size(12.0)
                .strong()
                .color(colors.success),
        );
        ui.add_space(4.0);
        helpers::key_value_row(ui, "Captured at", &outcome.captured_at, false);
        helpers::key_value_row(ui, "Status", &outcome.status, false);
        helpers::key_value_row(
            ui,
            "Recorded errors",
            &outcome.error_count.to_string(),
            false,
        );

        let coverage = &outcome.coverage;
        let limit_total = coverage.depth_limit_events
            + coverage.key_count_limit_events
            + coverage.value_count_limit_events
            + coverage.value_size_limit_events
            + coverage.snapshot_size_limit_events;
        helpers::key_value_row(ui, "Limit events", &limit_total.to_string(), false);
        helpers::key_value_row(
            ui,
            "Observations present",
            if coverage.has_successful_observations {
                "yes"
            } else {
                "no"
            },
            false,
        );

        if coverage.has_limit_events() {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(format!(
                    "Limit detail — depth: {}, keys: {}, values/key: {}, \
                     value size: {}, snapshot size: {}",
                    coverage.depth_limit_events,
                    coverage.key_count_limit_events,
                    coverage.value_count_limit_events,
                    coverage.value_size_limit_events,
                    coverage.snapshot_size_limit_events
                ))
                .size(11.0)
                .color(colors.warning),
            );
        }
    }
}

/// The capture screen managing independent Before and After slots.
#[derive(Default)]
pub struct CaptureScreen {
    before: CaptureSlot,
    after: CaptureSlot,
}

impl CaptureScreen {
    pub fn is_loading(&self) -> bool {
        self.before.is_loading() || self.after.is_loading()
    }

    /// Poll both slots. Call once per GUI frame.
    pub fn poll(&mut self) {
        self.before.poll();
        self.after.poll();
    }

    /// Poll and request a repaint while a capture is running. Returns true when a
    /// repaint was requested.
    pub fn update(&mut self, ui: &egui::Ui) -> bool {
        self.poll();
        if self.is_loading() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            return true;
        }
        false
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let colors = ThemeColors::from_style(ui.style());
        let repaint = self.update(ui);

        helpers::page_header(
            ui,
            "Capture snapshots",
            "Capture a before and after snapshot of the read-only Explorer preset, \
             then compare them on the Compare screen.",
        );

        let is_wide = ui.available_width() >= 900.0;
        if is_wide {
            ui.columns(2, |columns| {
                columns[0].vertical(|ui| self.before.show(ui, "Before snapshot", &colors));
                columns[1].vertical(|ui| self.after.show(ui, "After snapshot", &colors));
            });
        } else {
            self.before.show(ui, "Before snapshot", &colors);
            ui.add_space(12.0);
            self.after.show(ui, "After snapshot", &colors);
        }

        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(
                "Captures are read-only and are not restorable registry backups. \
                 A failed or cancelled attempt preserves the previous snapshot.",
            )
            .size(11.0)
            .color(colors.text_secondary),
        );

        if repaint {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    fn synthetic_outcome(path: &str) -> CaptureOutcome {
        CaptureOutcome {
            path: PathBuf::from(path),
            captured_at: "2026-12-05T00:00:00Z".into(),
            status: "Complete".into(),
            error_count: 0,
            coverage: CoverageEvidence::default(),
        }
    }

    fn wait_for(state: &mut CaptureJobState, generation: u64) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.is_loading() {
            state.poll(generation);
            assert!(Instant::now() < deadline, "capture worker timed out");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn capture_job_starts_idle() {
        let state = CaptureJobState::default();
        assert_eq!(state.kind(), CaptureJobKind::Idle);
        assert!(!state.is_loading());
    }

    #[test]
    fn capture_job_rejects_overlap() {
        let mut state = CaptureJobState::default();
        let (release_tx, release_rx) = mpsc::channel::<()>();

        assert!(
            state.start_with(0, Arc::new(AtomicBool::new(false)), move || {
                release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                Ok(synthetic_outcome("before.json"))
            },)
        );
        assert!(state.is_loading());

        // Overlapping start must be rejected.
        assert!(
            !state.start_with(1, Arc::new(AtomicBool::new(false)), || panic!(
                "overlapping capture must not start"
            ),)
        );

        release_tx.send(()).unwrap();
        wait_for(&mut state, 0);
        assert!(matches!(state, CaptureJobState::Finished(_)));
    }

    #[test]
    fn capture_job_cancel_allows_retry() {
        let mut state = CaptureJobState::default();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();

        assert!(state.start_with(0, cancel, move || {
            release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
            if cancel_clone.load(Ordering::Relaxed) {
                return Err("Capture cancelled".to_string());
            }
            Ok(synthetic_outcome("before.json"))
        },));

        assert!(state.cancel());
        release_tx.send(()).unwrap();
        wait_for(&mut state, 0);
        assert!(matches!(state, CaptureJobState::Error(_)));

        state.reset();
        assert_eq!(state.kind(), CaptureJobKind::Idle);
    }

    #[test]
    fn capture_job_stale_result_rejected() {
        let mut state = CaptureJobState::default();
        let (release_tx, release_rx) = mpsc::channel::<()>();

        assert!(
            state.start_with(0, Arc::new(AtomicBool::new(false)), move || {
                release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                Ok(synthetic_outcome("before.json"))
            },)
        );

        release_tx.send(()).unwrap();
        // Poll with a newer generation so the result is treated as stale.
        wait_for(&mut state, 1);
        assert!(matches!(state, CaptureJobState::Error(_)));
    }

    #[test]
    fn failed_capture_preserves_last_saved() {
        let mut slot = CaptureSlot {
            last_saved: Some(synthetic_outcome("old-before.json")),
            ..Default::default()
        };

        assert!(slot
            .job
            .start_with(0, Arc::new(AtomicBool::new(false)), || Err(
                "injected capture failure".to_string()
            ),));
        slot.generation = 0;

        let deadline = Instant::now() + Duration::from_secs(10);
        while slot.is_loading() {
            slot.poll();
            assert!(Instant::now() < deadline, "capture worker timed out");
            thread::sleep(Duration::from_millis(1));
        }

        assert!(matches!(slot.job, CaptureJobState::Error(_)));
        let preserved = slot
            .last_saved
            .as_ref()
            .expect("previous snapshot preserved");
        assert_eq!(preserved.path, PathBuf::from("old-before.json"));
    }

    #[test]
    fn successful_capture_replaces_last_saved() {
        let mut slot = CaptureSlot {
            last_saved: Some(synthetic_outcome("old-before.json")),
            ..Default::default()
        };

        assert!(slot
            .job
            .start_with(0, Arc::new(AtomicBool::new(false)), || Ok(
                synthetic_outcome("new-before.json")
            ),));
        slot.generation = 0;

        let deadline = Instant::now() + Duration::from_secs(10);
        while slot.is_loading() {
            slot.poll();
            assert!(Instant::now() < deadline, "capture worker timed out");
            thread::sleep(Duration::from_millis(1));
        }

        assert!(matches!(slot.job, CaptureJobState::Finished(_)));
        let saved = slot.last_saved.as_ref().expect("saved outcome");
        assert_eq!(saved.path, PathBuf::from("new-before.json"));
    }

    #[test]
    fn screen_reports_loading_state() {
        let mut screen = CaptureScreen::default();
        assert!(!screen.is_loading());

        let (release_tx, release_rx) = mpsc::channel::<()>();
        assert!(screen
            .before
            .job
            .start_with(0, Arc::new(AtomicBool::new(false)), move || {
                release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                Ok(synthetic_outcome("before.json"))
            },));
        screen.before.generation = 0;

        assert!(screen.is_loading());

        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while screen.is_loading() {
            screen.poll();
            assert!(Instant::now() < deadline, "capture worker timed out");
            thread::sleep(Duration::from_millis(1));
        }
        assert!(!screen.is_loading());
    }
}
