// winview-app/src/gui/compare_screen.rs
//
// Interactive snapshot comparison screen. Provides before/after file selectors,
// comparison controls, classification summary counts, a filterable and searchable
// paginated results table, and a side-by-side value detail panel for the selected
// entry. Runs import and comparison off the GUI thread via ComparisonJobState.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;

use super::comparison::{ComparisonJobKind, ComparisonJobState, GuiComparisonEntry, GuiSideValue};
use super::style::{helpers, ThemeColors};
use winview_core::model::{RawRegistryValue, ReadError, RegistryValue};

/// Entries per page for the paginated results table.
const PAGE_SIZE: usize = 50;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum ClassificationFilter {
    #[default]
    All,
    Added,
    Removed,
    Modified,
    Unchanged,
    Uncertain,
}

impl ClassificationFilter {
    fn all() -> [Self; 5] {
        [
            Self::Added,
            Self::Removed,
            Self::Modified,
            Self::Unchanged,
            Self::Uncertain,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Added => "Added",
            Self::Removed => "Removed",
            Self::Modified => "Modified",
            Self::Unchanged => "Unchanged",
            Self::Uncertain => "Uncertain",
        }
    }

    fn matches(self, classification: winview_core::compare::Classification) -> bool {
        match self {
            Self::All => true,
            Self::Added => classification == winview_core::compare::Classification::Added,
            Self::Removed => classification == winview_core::compare::Classification::Removed,
            Self::Modified => classification == winview_core::compare::Classification::Modified,
            Self::Unchanged => classification == winview_core::compare::Classification::Unchanged,
            Self::Uncertain => classification == winview_core::compare::Classification::Uncertain,
        }
    }
}

/// State for the compare screen.
pub struct CompareScreen {
    before_path: String,
    after_path: String,
    job: ComparisonJobState,
    generation: u64,

    show_unchanged: bool,
    filter: ClassificationFilter,
    search: String,
    selected_entry: Option<usize>, // index into filtered entries
    page: usize,
}

impl Default for CompareScreen {
    fn default() -> Self {
        Self {
            before_path: String::new(),
            after_path: String::new(),
            job: ComparisonJobState::default(),
            generation: 0,
            show_unchanged: false,
            filter: ClassificationFilter::All,
            search: String::new(),
            selected_entry: None,
            page: 1,
        }
    }
}

impl CompareScreen {
    /// Total pages for a given number of filtered entries (at least 1 page).
    pub fn total_pages(entry_count: usize) -> usize {
        (entry_count.div_ceil(PAGE_SIZE)).max(1)
    }

    pub fn is_job_loading(&self) -> bool {
        self.job.is_loading()
    }

    /// Call once per GUI frame. Returns true when the UI should request a repaint
    /// (e.g. while a job is loading).
    pub fn update(&mut self, ui: &egui::Ui) -> bool {
        let mut repaint = false;

        self.job.poll(self.generation);

        match self.job.kind() {
            ComparisonJobKind::Loading => {
                repaint = true;
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
            ComparisonJobKind::Finished => {
                // Reset selection when a new report arrives.
                self.selected_entry = None;
                self.page = 1;
            }
            _ => {}
        }

        repaint
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let colors = ThemeColors::from_style(ui.style());
        let repaint = self.update(ui);

        // Top: snapshot selectors and comparison controls
        self.show_selector_bar(ui, &colors);

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        // Middle: summary counts + filters + search
        self.show_summary_and_filters(ui, &colors);

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        // Results table
        self.show_results_table(ui, &colors);

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        // Status bar
        self.show_status_bar(ui, &colors);

        if repaint {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    fn show_selector_bar(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        egui::Frame::new()
            .fill(colors.panel_background)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                helpers::section_heading(ui, "Snapshot Comparison");

                ui.add_space(4.0);

                // Before snapshot
                ui.horizontal(|ui| {
                    ui.set_min_width(100.0);
                    ui.label("Before snapshot:");
                    ui.add_space(8.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.before_path)
                            .hint_text("C:\\path\\to\\before.json"),
                    );
                });

                ui.add_space(8.0);

                // After snapshot
                ui.horizontal(|ui| {
                    ui.set_min_width(100.0);
                    ui.label("After snapshot:");
                    ui.add_space(8.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.after_path)
                            .hint_text("C:\\path\\to\\after.json"),
                    );
                });

                ui.add_space(12.0);

                // Action buttons
                let loading = self.job.is_loading();
                let has_paths = !self.before_path.is_empty() && !self.after_path.is_empty();

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!loading && has_paths, helpers::primary_button("Compare"))
                        .clicked()
                    {
                        self.start_comparison();
                    }

                    ui.add_space(8.0);

                    if ui
                        .add_enabled(loading, egui::Button::new("Cancel"))
                        .clicked()
                    {
                        self.job.cancel();
                    }

                    ui.add_space(8.0);

                    if ui
                        .add_enabled(!loading, egui::Button::new("Clear both"))
                        .clicked()
                    {
                        self.before_path.clear();
                        self.after_path.clear();
                        self.job.reset();
                        self.generation += 1;
                        self.selected_entry = None;
                        self.page = 1;
                        self.search.clear();
                    }

                    ui.add_space(8.0);

                    if ui
                        .add_enabled(
                            !loading
                                && matches!(
                                    self.job.kind(),
                                    ComparisonJobKind::Finished | ComparisonJobKind::Error
                                ),
                            egui::Button::new("Replace snapshots"),
                        )
                        .clicked()
                    {
                        self.job.reset();
                        self.generation += 1;
                        self.selected_entry = None;
                        self.page = 1;
                        self.search.clear();
                    }
                });

                // Show selected filenames
                if !self.before_path.is_empty() || !self.after_path.is_empty() {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Selected:");
                        ui.add_space(8.0);
                        if !self.before_path.is_empty() {
                            ui.label(
                                egui::RichText::new(format!("Before: {}", self.before_path))
                                    .size(12.0)
                                    .color(colors.text_secondary),
                            );
                        }
                        if !self.after_path.is_empty() {
                            ui.label(
                                egui::RichText::new(format!("After: {}", self.after_path))
                                    .size(12.0)
                                    .color(colors.text_secondary),
                            );
                        }
                    });
                }
            });
    }

    fn show_summary_and_filters(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        let report = match &self.job {
            super::comparison::ComparisonJobState::Finished(ref r) => &r.report,
            _ => return,
        };

        let counts = &report.counts;

        // Summary cards
        ui.horizontal_wrapped(|ui| {
            ui.set_min_width(200.0);

            helpers::summary_card(
                ui,
                "Added",
                &counts.added.to_string(),
                Some("values present only after"),
            );
            ui.add_space(8.0);
            helpers::summary_card(
                ui,
                "Removed",
                &counts.removed.to_string(),
                Some("values present only before"),
            );
            ui.add_space(8.0);
            helpers::summary_card(
                ui,
                "Modified",
                &counts.modified.to_string(),
                Some("values changed between snapshots"),
            );
            ui.add_space(8.0);
            helpers::summary_card(
                ui,
                "Unchanged",
                &counts.unchanged.to_string(),
                Some("identical on both sides"),
            );
            ui.add_space(8.0);
            helpers::summary_card(
                ui,
                "Uncertain",
                &counts.uncertain.to_string(),
                Some("incomplete or conflicting evidence"),
            );
            ui.add_space(8.0);
            helpers::summary_card(
                ui,
                "Total",
                &counts.total().to_string(),
                Some("compared identities"),
            );
        });

        ui.add_space(12.0);

        // Filters
        helpers::section_heading(ui, "Filter by classification");

        let mut filter_changed = false;
        ui.horizontal_wrapped(|ui| {
            for f in ClassificationFilter::all() {
                let selected = self.filter == f;
                let button = egui::Button::new(f.label());
                let response = if selected {
                    ui.add_enabled(false, button)
                } else {
                    ui.add(button)
                };
                if response.clicked() {
                    self.filter = f;
                    self.page = 1;
                    filter_changed = true;
                }
                ui.add_space(4.0);
            }
        });

        ui.add_space(8.0);

        // Show unchanged toggle
        ui.horizontal(|ui| {
            let mut show = self.show_unchanged;
            let response = ui.checkbox(&mut show, "Show unchanged entries");
            if response.changed() {
                self.show_unchanged = show;
                self.page = 1;
            }
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("Unchanged entries are hidden by default.")
                    .size(11.0)
                    .color(colors.text_secondary),
            );
        });

        ui.add_space(8.0);

        // Search
        helpers::section_heading(ui, "Search");

        ui.horizontal(|ui| {
            ui.label("Registry path or value name:");
            ui.add_space(8.0);
            let search_response = ui.text_edit_singleline(&mut self.search);
            if search_response.changed() {
                self.page = 1;
            }
        });

        if filter_changed || self.search.is_empty() && self.selected_entry.is_some() {
            // Keep selection valid if possible
        }
    }

    fn show_results_table(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        let report = match &self.job {
            super::comparison::ComparisonJobState::Finished(ref r) => &r.report,
            _ => {
                ui.label("Select two snapshots and click Compare to see results.");
                return;
            }
        };

        // Build filtered entries
        let filtered: Vec<&GuiComparisonEntry> = report
            .entries
            .iter()
            .filter(|entry| {
                if !self.show_unchanged
                    && entry.classification == winview_core::compare::Classification::Unchanged
                {
                    return false;
                }
                if !self.filter.matches(entry.classification) {
                    return false;
                }
                if !self.search.is_empty() {
                    let search_lower = self.search.to_lowercase();
                    let key_lower = entry.key_path.to_lowercase();
                    let name_lower = entry.value_name.to_lowercase();
                    if !key_lower.contains(&search_lower) && !name_lower.contains(&search_lower) {
                        return false;
                    }
                }
                true
            })
            .collect();

        let total_pages = (filtered.len().div_ceil(PAGE_SIZE)).max(1);
        if self.page > total_pages {
            self.page = total_pages;
        }

        let start = (self.page - 1) * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(filtered.len());
        let page_entries: Vec<&GuiComparisonEntry> = filtered[start..end].to_vec();

        helpers::section_heading(ui, "Comparison results");

        // Results count info
        ui.label(
            egui::RichText::new(format!(
                "Showing {}-{} of {} matching entries (page {}/{})",
                start + 1,
                end,
                filtered.len(),
                self.page,
                total_pages
            ))
            .size(12.0)
            .color(ThemeColors::from_style(ui.style()).text_secondary),
        );

        ui.add_space(8.0);

        if page_entries.is_empty() {
            ui.label(
                egui::RichText::new("No matching entries.")
                    .size(13.0)
                    .color(colors.text_secondary),
            );
            return;
        }

        // Table header
        egui::Grid::new("comparison_results")
            .num_columns(6)
            .striped(true)
            .min_col_width(80.0)
            .show(ui, |ui| {
                ui.strong("Classification");
                ui.strong("Hive");
                ui.strong("Key path");
                ui.strong("Value name");
                ui.strong("Before");
                ui.strong("After");
                ui.end_row();

                for (idx, entry) in page_entries.iter().enumerate() {
                    let global_index = start + idx;
                    let is_selected = self.selected_entry == Some(global_index);

                    let class_color = match entry.classification {
                        winview_core::compare::Classification::Added => colors.success,
                        winview_core::compare::Classification::Removed => colors.error,
                        winview_core::compare::Classification::Modified => colors.warning,
                        winview_core::compare::Classification::Unchanged => colors.success,
                        winview_core::compare::Classification::Uncertain => colors.warning,
                    };

                    let row_response = ui.selectable_label(
                        is_selected,
                        egui::RichText::new(format!("{:?}", entry.classification))
                            .color(class_color)
                            .strong(),
                    );
                    if row_response.clicked() {
                        self.selected_entry = Some(global_index);
                    }

                    ui.label(
                        egui::RichText::new(match entry.root {
                            winview_core::RootKey::Hkcu => "HKCU",
                            winview_core::RootKey::Hklm => "HKLM",
                        })
                        .size(12.0),
                    );
                    ui.label(
                        egui::RichText::new(&entry.key_path)
                            .size(12.0)
                            .color(colors.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new(if entry.value_name.is_empty() {
                            "(Default)".to_string()
                        } else {
                            entry.value_name.clone()
                        })
                        .size(12.0),
                    );

                    // Before preview
                    let before_preview = value_preview(&entry.before);
                    ui.label(
                        egui::RichText::new(before_preview)
                            .size(11.0)
                            .color(colors.text_secondary),
                    );

                    // After preview
                    let after_preview = value_preview(&entry.after);
                    ui.label(
                        egui::RichText::new(after_preview)
                            .size(11.0)
                            .color(colors.text_secondary),
                    );

                    ui.end_row();
                }
            });

        // Pagination
        if total_pages > 1 {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.page > 1, egui::Button::new("Previous"))
                    .clicked()
                {
                    self.page -= 1;
                }
                ui.add_space(8.0);
                ui.label(format!("Page {} of {}", self.page, total_pages));
                ui.add_space(8.0);
                if ui
                    .add_enabled(self.page < total_pages, egui::Button::new("Next"))
                    .clicked()
                {
                    self.page += 1;
                }
            });
        }

        // Detail panel for selected entry
        if let Some(selected) = self.selected_entry {
            if selected < filtered.len() {
                let entry = filtered[selected];
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(16.0);
                self.show_entry_detail(ui, entry, colors);
            }
        }
    }

    fn show_entry_detail(
        &self,
        ui: &mut egui::Ui,
        entry: &GuiComparisonEntry,
        colors: &ThemeColors,
    ) {
        let available_width = ui.available_width();
        let is_wide = available_width >= 900.0;

        egui::Frame::new()
            .fill(colors.panel_background)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                helpers::section_heading(ui, "Value detail");

                ui.horizontal(|ui| {
                    ui.strong("Entry:");
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{}\\{} (value: {:?})",
                            entry.key_path,
                            match entry.root {
                                winview_core::RootKey::Hkcu => "HKCU",
                                winview_core::RootKey::Hklm => "HKLM",
                            },
                            if entry.value_name.is_empty() {
                                "(Default)"
                            } else {
                                &entry.value_name
                            }
                        ))
                        .size(13.0)
                        .color(colors.text),
                    );
                });

                ui.add_space(8.0);

                if is_wide {
                    // Side-by-side before/after
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            self.show_side_detail(ui, "Before", &entry.before, colors);
                        });
                        columns[1].vertical(|ui| {
                            self.show_side_detail(ui, "After", &entry.after, colors);
                        });
                    });
                } else {
                    self.show_side_detail(ui, "Before", &entry.before, colors);
                    ui.add_space(8.0);
                    self.show_side_detail(ui, "After", &entry.after, colors);
                }

                if let Some(reason) = &entry.reason {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(format!("Reason: {reason}"))
                            .size(12.0)
                            .color(colors.warning)
                            .italics(),
                    );
                }

                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Previews are bounded and are not a complete raw payload dump.",
                    )
                    .size(10.0)
                    .color(colors.text_secondary),
                );
            });
    }

    fn show_side_detail(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        side: &GuiSideValue,
        colors: &ThemeColors,
    ) {
        helpers::section_heading(ui, label);

        // Observations
        if !side.observations.is_empty() {
            for (i, obs) in side.observations.iter().enumerate() {
                if i > 0 {
                    ui.add_space(4.0);
                }
                ui.label(
                    egui::RichText::new(format!("Observation {}:", i + 1))
                        .size(12.0)
                        .color(colors.text_secondary),
                );
                ui.add_space(4.0);
                egui::Grid::new(format!("{label}_obs_{i}"))
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("Type ID:");
                        ui.label(obs.raw_type_id.to_string());
                        ui.end_row();
                        ui.label("Size:");
                        ui.label(format!("{} bytes", obs.raw_bytes.len()));
                        ui.end_row();
                        ui.label("Hex preview:");
                        ui.monospace(hex_preview(&obs.raw_bytes));
                        ui.end_row();
                        if let Some(decoded) = &obs.decoded {
                            ui.label("Decoded:");
                            ui.label(decoded_preview(decoded));
                            ui.end_row();
                        }
                        ui.label("Source:");
                        ui.label(source_label(obs.source));
                        ui.end_row();
                    });
                ui.add_space(8.0);
            }
        }

        // Absence
        if side.absent {
            ui.label(
                egui::RichText::new("Absence: explicitly evidenced (ValueNotFound)")
                    .size(12.0)
                    .color(colors.warning),
            );
            ui.add_space(4.0);
        }

        // Failures
        for failure in &side.failures {
            let (status, detail) = read_error_label(failure);
            ui.label(
                egui::RichText::new(format!("Read failure: {status}"))
                    .size(12.0)
                    .color(colors.error),
            );
            ui.label(
                egui::RichText::new(detail.to_string())
                    .size(11.0)
                    .color(colors.text_secondary),
            );
            ui.add_space(4.0);
        }

        // Flags
        if side.contradictory {
            ui.label(
                egui::RichText::new("Contradictory: observation contradicts its snapshot context")
                    .size(12.0)
                    .color(colors.warning),
            );
            ui.add_space(4.0);
        }
        if side.unresolved {
            ui.label(
                egui::RichText::new("Unresolved: policy path could not be attributed to a hive")
                    .size(12.0)
                    .color(colors.warning),
            );
            ui.add_space(4.0);
        }

        if side.is_missing() {
            ui.label(
                egui::RichText::new("No observation")
                    .size(12.0)
                    .color(colors.text_secondary),
            );
        }
    }

    fn show_status_bar(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        let kind = self.job.kind();
        match kind {
            ComparisonJobKind::Idle => {
                ui.label(
                    egui::RichText::new("Ready. Select two snapshots and click Compare.")
                        .color(colors.text_secondary),
                );
            }
            ComparisonJobKind::Loading => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Comparing snapshots...").color(colors.text_secondary),
                    );
                });
            }
            ComparisonJobKind::Finished => {
                ui.label(egui::RichText::new("Comparison complete.").color(colors.success));
            }
            ComparisonJobKind::Error => {
                let error = match &self.job {
                    super::comparison::ComparisonJobState::Error(e) => e.clone(),
                    _ => String::new(),
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Error: {error}")).color(colors.error));
                    ui.add_space(8.0);
                    if ui.button("Retry").clicked() {
                        self.job.reset();
                        self.generation += 1;
                    }
                });
            }
        }
    }

    fn start_comparison(&mut self) {
        if self.job.is_loading() {
            return;
        }

        let before = PathBuf::from(self.before_path.clone());
        let after = PathBuf::from(self.after_path.clone());

        self.generation += 1;
        let gen = self.generation;

        self.selected_entry = None;
        self.page = 1;

        self.job.start(gen, before, after);
    }
}

fn hex_preview(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "(Empty payload)".to_string();
    }
    let mut out = String::new();
    for (i, byte) in bytes.iter().take(64).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&format!("{byte:02X}"));
    }
    if bytes.len() > 64 {
        out.push_str(&format!(" … ({} additional bytes)", bytes.len() - 64));
    }
    out
}

fn decoded_preview(value: &RegistryValue) -> String {
    match value {
        RegistryValue::String(text) => {
            if text.is_empty() {
                "(Empty string)".to_string()
            } else {
                let mut chars = text.chars();
                let out: String = chars.by_ref().take(160).collect();
                if chars.next().is_some() {
                    format!("{out}…")
                } else {
                    out
                }
            }
        }
        RegistryValue::ExpandString(text) => {
            if text.is_empty() {
                "(Empty string)".to_string()
            } else {
                text.clone()
            }
        }
        RegistryValue::Dword(number) => number.to_string(),
        RegistryValue::Qword(number) => number.to_string(),
        RegistryValue::Binary(bytes) => hex_preview(bytes),
        RegistryValue::MultiString(items) => {
            if items.is_empty() {
                "(Empty multi-string)".to_string()
            } else {
                items
                    .iter()
                    .take(8)
                    .map(|i| i.as_str())
                    .collect::<Vec<_>>()
                    .join(" | ")
            }
        }
    }
}

fn value_preview(side: &GuiSideValue) -> String {
    if side.is_missing() {
        "<no observation>".to_string()
    } else if side.absent {
        "<absent>".to_string()
    } else if !side.failures.is_empty() {
        "<read failed>".to_string()
    } else if side.observations.len() > 1 {
        format!("conflicting ({} observations)", side.observations.len())
    } else {
        let obs = &side.observations[0];
        let type_name = match obs.raw_type_id {
            1 => "REG_SZ",
            2 => "REG_EXPAND_SZ",
            3 => "REG_BINARY",
            4 => "REG_DWORD",
            7 => "REG_MULTI_SZ",
            11 => "REG_QWORD",
            0 => "REG_NONE",
            other => return format!("REG_OTHER({other})"),
        };
        format!("{type_name}: {}", decoded_preview_short(obs))
    }
}

fn decoded_preview_short(obs: &RawRegistryValue) -> String {
    match &obs.decoded {
        Some(RegistryValue::String(text)) => {
            if text.is_empty() {
                "(empty)".to_string()
            } else {
                text.chars().take(40).collect::<String>()
            }
        }
        Some(RegistryValue::Dword(n)) => n.to_string(),
        Some(RegistryValue::Qword(n)) => n.to_string(),
        Some(RegistryValue::Binary(b)) => {
            if b.is_empty() {
                "(empty)".to_string()
            } else {
                format!("{} bytes", b.len())
            }
        }
        Some(RegistryValue::MultiString(items)) => format!("{} strings", items.len()),
        Some(RegistryValue::ExpandString(text)) => {
            if text.is_empty() {
                "(empty)".to_string()
            } else {
                text.chars().take(40).collect::<String>()
            }
        }
        None => format!("{} bytes", obs.raw_bytes.len()),
    }
}

fn source_label(source: winview_core::model::ObservationSource) -> &'static str {
    match source {
        winview_core::model::ObservationSource::HkcuFolderTypes => "HKCU FolderTypes",
        winview_core::model::ObservationSource::HklmFolderTypes => "HKLM FolderTypes",
        winview_core::model::ObservationSource::HkcuBags => "HKCU Bags",
        winview_core::model::ObservationSource::HkcuStreams => "HKCU Streams",
        winview_core::model::ObservationSource::HkcuAdvanced => "HKCU Advanced",
        winview_core::model::ObservationSource::HkcuClsid => "HKCU CLSID",
        winview_core::model::ObservationSource::HkcuPolicies => "HKCU Policies",
        winview_core::model::ObservationSource::HklmPolicies => "HKLM Policies",
    }
}

fn read_error_label(error: &ReadError) -> (&'static str, &str) {
    match error {
        ReadError::KeyNotFound { path } => ("Key not found", path.as_str()),
        ReadError::ValueNotFound { name } => ("Value not found", name.as_str()),
        ReadError::AccessDenied { path } => ("Access denied", path.as_str()),
        ReadError::Other(message) => ("Read failed", message.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classification_filter_matches() {
        assert!(ClassificationFilter::Added.matches(winview_core::compare::Classification::Added));
        assert!(
            !ClassificationFilter::Added.matches(winview_core::compare::Classification::Removed)
        );
        assert!(ClassificationFilter::All.matches(winview_core::compare::Classification::Unchanged));
        assert!(ClassificationFilter::Uncertain
            .matches(winview_core::compare::Classification::Uncertain));
        assert!(!ClassificationFilter::Unchanged
            .matches(winview_core::compare::Classification::Modified));
        assert!(ClassificationFilter::Unchanged
            .matches(winview_core::compare::Classification::Unchanged));
    }

    #[test]
    fn page_size_constant() {
        assert_eq!(PAGE_SIZE, 50);
    }

    #[test]
    fn total_pages_for_entry_counts() {
        assert_eq!(CompareScreen::total_pages(0), 1);
        assert_eq!(CompareScreen::total_pages(1), 1);
        assert_eq!(CompareScreen::total_pages(50), 1);
        assert_eq!(CompareScreen::total_pages(51), 2);
        assert_eq!(CompareScreen::total_pages(100), 2);
        assert_eq!(CompareScreen::total_pages(101), 3);
    }
}
