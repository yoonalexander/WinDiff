// winview-app/src/gui/style.rs

use eframe::egui;

/// Centralized WinDiff light-theme palette.
///
/// Every screen and helper derives its colors from this module so the visual
/// direction stays consistent and readable. The palette is a clean white and
/// blue native-Windows utility look.
pub mod palette {
    use eframe::egui::Color32;

    /// Main content background.
    pub const BACKGROUND: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    /// Sidebar background (light blue-gray).
    pub const SIDEBAR: Color32 = Color32::from_rgb(0xF5, 0xF8, 0xFC);
    /// Secondary surfaces such as cards and detail panels.
    pub const SURFACE: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
    /// Primary accent (blue).
    pub const ACCENT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
    /// Selected navigation / selected row background.
    pub const SELECTION: Color32 = Color32::from_rgb(0xDC, 0xEA, 0xFF);
    /// Primary text.
    pub const TEXT: Color32 = Color32::from_rgb(0x1E, 0x29, 0x3B);
    /// Secondary text.
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);
    /// Borders and separators.
    pub const BORDER: Color32 = Color32::from_rgb(0xDC, 0xE4, 0xEE);
    /// Success state.
    pub const SUCCESS: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
    /// Error state.
    pub const ERROR: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
    /// Warning state.
    pub const WARNING: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
    /// Subtle hover fill for interactive surfaces.
    pub const HOVER: Color32 = Color32::from_rgb(0xEA, 0xF2, 0xFE);
    /// Disabled control fill.
    pub const DISABLED: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
}

/// Shared visual style configuration for the application.
///
/// Configured once at startup and applied globally. The application forces a
/// single light theme regardless of the Windows system theme so text is always
/// dark-on-light and readable.
pub fn configure_style(ctx: &egui::Context) {
    use palette as p;

    // Force light mode regardless of the OS/window theme preference. This is the
    // key fix for the previous dark-background/dark-text regression: egui's
    // default preference is `System`, which on a dark-mode host selected the
    // dark visuals while the app painted dark text.
    ctx.set_theme(egui::ThemePreference::Light);

    let mut style = (*ctx.style_of(egui::Theme::Light)).clone();

    // Typography
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(24.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(14.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(13.0, egui::FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(12.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(14.0, egui::FontFamily::Proportional),
    );

    // Spacing
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.window_margin = egui::Margin::symmetric(16, 16);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.indent = 16.0;

    // Corner radius
    let radius = egui::CornerRadius::same(6);
    style.visuals.window_corner_radius = radius;
    style.visuals.menu_corner_radius = radius;

    // Surfaces and text
    let visuals = &mut style.visuals;
    visuals.dark_mode = false;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(p::TEXT_SECONDARY);
    visuals.panel_fill = p::BACKGROUND;
    visuals.window_fill = p::BACKGROUND;
    visuals.extreme_bg_color = p::SURFACE;
    visuals.text_edit_bg_color = Some(p::BACKGROUND);
    visuals.faint_bg_color = p::SURFACE;
    visuals.code_bg_color = p::DISABLED;
    visuals.window_stroke = egui::Stroke::new(1.0, p::BORDER);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.warn_fg_color = p::WARNING;
    visuals.error_fg_color = p::ERROR;
    visuals.hyperlink_color = p::ACCENT;

    // Selection (selected rows, selected text, selected nav items)
    visuals.selection.bg_fill = p::SELECTION;
    visuals.selection.stroke = egui::Stroke::new(1.0, p::ACCENT);

    // Text cursor
    visuals.text_cursor.stroke = egui::Stroke::new(1.5, p::ACCENT);

    // Widget states: readable dark text on light fills in every state.
    let w = &mut visuals.widgets;

    w.noninteractive.bg_fill = p::SURFACE;
    w.noninteractive.weak_bg_fill = p::SURFACE;
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0, p::BORDER);
    w.noninteractive.corner_radius = radius;
    w.noninteractive.expansion = 0.0;

    w.inactive.bg_fill = p::BACKGROUND;
    w.inactive.weak_bg_fill = p::BACKGROUND;
    w.inactive.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.inactive.bg_stroke = egui::Stroke::new(1.0, p::BORDER);
    w.inactive.corner_radius = radius;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = p::HOVER;
    w.hovered.weak_bg_fill = p::HOVER;
    w.hovered.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.hovered.bg_stroke = egui::Stroke::new(1.0, p::ACCENT);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p::SELECTION;
    w.active.weak_bg_fill = p::SELECTION;
    w.active.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.active.bg_stroke = egui::Stroke::new(1.0, p::ACCENT);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open.bg_fill = p::SELECTION;
    w.open.weak_bg_fill = p::SELECTION;
    w.open.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.open.bg_stroke = egui::Stroke::new(1.0, p::ACCENT);
    w.open.corner_radius = radius;
    w.open.expansion = 0.0;

    // Consistent button sizing
    style.spacing.interact_size = egui::vec2(100.0, 32.0);

    // Apply the same light style to both stored themes so a stray theme switch
    // can never reintroduce the dark rendering.
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style_of(egui::Theme::Dark, style);
}

/// Semantic color helpers derived from the active (light) theme.
#[derive(Copy, Clone, Debug)]
pub struct ThemeColors {
    pub background: egui::Color32,
    pub sidebar: egui::Color32,
    pub panel_background: egui::Color32,
    pub text: egui::Color32,
    pub text_secondary: egui::Color32,
    pub border: egui::Color32,
    pub accent: egui::Color32,
    pub selection: egui::Color32,
    pub success: egui::Color32,
    pub warning: egui::Color32,
    pub error: egui::Color32,
}

impl ThemeColors {
    /// Returns the centralized light palette. The application forces light mode,
    /// so the palette is returned directly rather than inferred from the style.
    pub fn from_style(_style: &egui::Style) -> Self {
        use palette as p;
        Self {
            background: p::BACKGROUND,
            sidebar: p::SIDEBAR,
            panel_background: p::SURFACE,
            text: p::TEXT,
            text_secondary: p::TEXT_SECONDARY,
            border: p::BORDER,
            accent: p::ACCENT,
            selection: p::SELECTION,
            success: p::SUCCESS,
            warning: p::WARNING,
            error: p::ERROR,
        }
    }
}

/// Reusable presentation helpers.
pub mod helpers {
    use super::*;

    /// A primary action button: blue fill with white text.
    pub fn primary_button(label: &str) -> egui::Button<'static> {
        egui::Button::new(egui::RichText::new(label.to_string()).color(egui::Color32::WHITE))
            .fill(palette::ACCENT)
            .stroke(egui::Stroke::new(1.0, palette::ACCENT))
    }

    /// Render a summary card with a title, value, and optional subtitle.
    pub fn summary_card(ui: &mut egui::Ui, title: &str, value: &str, subtitle: Option<&str>) {
        let colors = ThemeColors::from_style(&ui.style());

        egui::Frame::new()
            .fill(colors.panel_background)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .size(12.0)
                            .color(colors.text_secondary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(value)
                            .size(22.0)
                            .strong()
                            .color(colors.text),
                    );
                    if let Some(sub) = subtitle {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(sub)
                                .size(11.0)
                                .color(colors.text_secondary),
                        );
                    }
                });
            });
    }

    /// Render a status badge with color coding.
    pub fn status_badge(ui: &mut egui::Ui, text: &str, kind: StatusKind) {
        let colors = ThemeColors::from_style(&ui.style());
        let (bg, fg) = match kind {
            StatusKind::Success => (colors.success.gamma_multiply(0.15), colors.success),
            StatusKind::Warning => (colors.warning.gamma_multiply(0.15), colors.warning),
            StatusKind::Error => (colors.error.gamma_multiply(0.15), colors.error),
            StatusKind::Info => (colors.accent.gamma_multiply(0.15), colors.accent),
            StatusKind::Neutral => (colors.border.gamma_multiply(0.15), colors.text_secondary),
        };

        egui::Frame::new()
            .fill(bg)
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(text).size(12.0).strong().color(fg));
            });
    }

    /// Render a section heading with consistent styling.
    pub fn section_heading(ui: &mut egui::Ui, text: &str) {
        let colors = ThemeColors::from_style(&ui.style());
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(text)
                .size(17.0)
                .strong()
                .color(colors.text),
        );
        ui.add_space(8.0);
    }

    /// Render a page title with description.
    pub fn page_header(ui: &mut egui::Ui, title: &str, description: &str) {
        let colors = ThemeColors::from_style(&ui.style());
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(24.0)
                    .strong()
                    .color(colors.text),
            );
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(description)
                    .size(13.0)
                    .color(colors.text_secondary),
            );
        });
        ui.add_space(12.0);
    }

    /// Render a key-value pair with proper text wrapping and optional monospace.
    pub fn key_value_row(ui: &mut egui::Ui, key: &str, value: &str, monospace: bool) {
        let colors = ThemeColors::from_style(&ui.style());
        ui.horizontal(|ui| {
            ui.set_min_width(160.0);
            ui.label(
                egui::RichText::new(key)
                    .size(13.0)
                    .color(colors.text_secondary),
            );
            ui.add_space(12.0);
            if monospace {
                ui.monospace(egui::RichText::new(value).size(13.0).color(colors.text));
            } else {
                ui.label(egui::RichText::new(value).size(13.0).color(colors.text));
            }
        });
    }

    /// Render a read-only text field that supports selection and wrapping.
    pub fn readonly_text(ui: &mut egui::Ui, text: &str, monospace: bool) {
        let text_style = if monospace {
            egui::TextStyle::Monospace
        } else {
            egui::TextStyle::Body
        };
        ui.add(
            egui::TextEdit::multiline(&mut text.to_string())
                .font(text_style)
                .desired_width(f32::INFINITY)
                .desired_rows(1)
                .interactive(false)
                .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT)),
        );
    }

    /// Render a clickable navigation item with consistent styling.
    pub fn nav_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
        let colors = ThemeColors::from_style(&ui.style());
        let response =
            ui.allocate_response(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());

        let bg = if selected {
            colors.selection
        } else if response.hovered() {
            colors.accent.gamma_multiply(0.06)
        } else {
            egui::Color32::TRANSPARENT
        };

        if bg != egui::Color32::TRANSPARENT {
            ui.painter().rect_filled(response.rect, 6.0, bg);
        }

        if selected {
            ui.painter().rect_stroke(
                response.rect,
                6.0,
                egui::Stroke::new(2.0, colors.accent),
                egui::StrokeKind::Outside,
            );
        }

        let text_pos = response.rect.left_top() + egui::vec2(12.0, 10.0);
        ui.painter().text(
            text_pos,
            egui::Align2::LEFT_TOP,
            label,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
            if selected { colors.accent } else { colors.text },
        );

        response
    }

    pub fn nav_item_small(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
        let colors = ThemeColors::from_style(&ui.style());
        let response = ui.allocate_response(
            egui::vec2(ui.available_width().min(140.0), 32.0),
            egui::Sense::click(),
        );

        let bg = if selected {
            colors.selection
        } else if response.hovered() {
            colors.accent.gamma_multiply(0.06)
        } else {
            egui::Color32::TRANSPARENT
        };

        if bg != egui::Color32::TRANSPARENT {
            ui.painter().rect_filled(response.rect, 4.0, bg);
        }

        if selected {
            ui.painter().rect_stroke(
                response.rect,
                4.0,
                egui::Stroke::new(2.0, colors.accent),
                egui::StrokeKind::Outside,
            );
        }

        let text_pos = response.rect.center();
        ui.painter().text(
            text_pos,
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            if selected { colors.accent } else { colors.text },
        );

        response
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Success,
    Warning,
    Error,
    Info,
    Neutral,
}

/// Width breakpoints for responsive layout.
pub const SIDEBAR_WIDTH: f32 = 200.0;
pub const SIDEBAR_MIN_WIDTH: f32 = 180.0;
pub const SIDEBAR_MAX_WIDTH: f32 = 210.0;
pub const FOLDER_LIST_WIDTH: f32 = 320.0;
pub const FOLDER_LIST_MIN_WIDTH: f32 = 280.0;
pub const FOLDER_LIST_MAX_WIDTH: f32 = 340.0;
pub const WIDE_WINDOW_THRESHOLD: f32 = 900.0;

/// Get the sidebar width based on available space.
pub fn sidebar_width(available: f32) -> f32 {
    if available >= WIDE_WINDOW_THRESHOLD {
        SIDEBAR_WIDTH.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
    } else {
        0.0
    }
}

/// Get the folder list width based on available space.
pub fn folder_list_width(available: f32) -> f32 {
    if available >= WIDE_WINDOW_THRESHOLD {
        FOLDER_LIST_WIDTH.clamp(FOLDER_LIST_MIN_WIDTH, FOLDER_LIST_MAX_WIDTH)
    } else {
        available * 0.5
    }
}
