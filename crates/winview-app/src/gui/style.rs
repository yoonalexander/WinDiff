// winview-app/src/gui/style.rs
//
// Centralized WinDiff design system. Every screen and helper derives colors,
// spacing, typography and component structure from this module. Do not hardcode
// raw colors or pixel margins in screen code — use the tokens and helpers here.

use eframe::egui;

/// Semantic color tokens (sRGB). Exact values used by the renderer.
pub mod palette {
    use eframe::egui::Color32;

    /// Application background behind content.
    pub const CANVAS: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
    /// Content surfaces: panels, cards, tables.
    pub const SURFACE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    /// Navigation / master-list background.
    pub const SIDEBAR: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);

    /// Primary text.
    pub const TEXT: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
    /// Secondary text.
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);
    /// Muted text and hints (use on white surfaces only).
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);

    /// Decorative separators, card outlines, grid lines.
    pub const BORDER: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
    /// Input / control boundaries.
    pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

    /// Primary accent (blue).
    pub const ACCENT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x1D, 0x4E, 0xD8);
    pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x1E, 0x40, 0xAF);
    /// Selected row / selected navigation fill.
    pub const SELECTION: Color32 = Color32::from_rgb(0xDB, 0xEA, 0xFE);
    /// Subtle hover fill.
    pub const HOVER: Color32 = Color32::from_rgb(0xEF, 0xF6, 0xFF);
    /// Keyboard focus indicator.
    pub const FOCUS: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);

    pub const DISABLED_BG: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
    pub const DISABLED_TEXT: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

    /// Success / added.
    pub const SUCCESS: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
    /// Warning / modified.
    pub const WARNING: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
    /// Error / removed.
    pub const ERROR: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);
    /// Uncertain evidence (shares warning hue).
    pub const UNCERTAIN: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);

    // Subtle status backgrounds (for chips/badges).
    pub const SUCCESS_BG: Color32 = Color32::from_rgb(0xDC, 0xFC, 0xE7);
    pub const WARNING_BG: Color32 = Color32::from_rgb(0xFE, 0xF3, 0xC7);
    pub const ERROR_BG: Color32 = Color32::from_rgb(0xFE, 0xE2, 0xE2);
    pub const INFO_BG: Color32 = Color32::from_rgb(0xDB, 0xEA, 0xFE);
    pub const NEUTRAL_BG: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);

    /// Backwards-compatible aliases used by older call sites.
    pub const BACKGROUND: Color32 = SURFACE;
    pub const SURFACE_ALT: Color32 = CANVAS;
}

/// 4px spacing grid.
pub mod space {
    pub const SP1: f32 = 4.0;
    pub const SP2: f32 = 8.0;
    pub const SP3: f32 = 12.0;
    pub const SP4: f32 = 16.0;
    pub const SP5: f32 = 20.0;
    pub const SP6: f32 = 24.0;
    pub const SP8: f32 = 32.0;
    pub const SP12: f32 = 48.0;

    /// Integer margin tokens (egui `Margin` uses `i8`).
    pub const M1: i8 = 4;
    pub const M2: i8 = 8;
    pub const M3: i8 = 12;
    pub const M4: i8 = 16;
    pub const M6: i8 = 24;

    /// Standard page margin.
    pub const PAGE: f32 = SP6;
}

/// Semantic type scale (points at 1.0 scale).
pub mod text {
    use eframe::egui::{FontFamily, FontId};

    pub const TITLE: f32 = 26.0;
    pub const SUBTITLE: f32 = 20.0;
    pub const SECTION: f32 = 17.0;
    pub const BODY: f32 = 14.0;
    pub const SMALL: f32 = 12.0;
    pub const MICRO: f32 = 11.0;
    pub const MONO: f32 = 13.0;

    pub fn title() -> FontId {
        FontId::new(TITLE, FontFamily::Proportional)
    }
    pub fn subtitle() -> FontId {
        FontId::new(SUBTITLE, FontFamily::Proportional)
    }
    pub fn section() -> FontId {
        FontId::new(SECTION, FontFamily::Proportional)
    }
    pub fn body() -> FontId {
        FontId::new(BODY, FontFamily::Proportional)
    }
    pub fn small() -> FontId {
        FontId::new(SMALL, FontFamily::Proportional)
    }
    pub fn micro() -> FontId {
        FontId::new(MICRO, FontFamily::Proportional)
    }
    pub fn mono() -> FontId {
        FontId::new(MONO, FontFamily::Monospace)
    }
}

/// Corner radii.
pub mod radius {
    use eframe::egui::CornerRadius;
    pub const SM: u8 = 4;
    pub const MD: u8 = 6;
    pub fn sm() -> CornerRadius {
        CornerRadius::same(SM)
    }
    pub fn md() -> CornerRadius {
        CornerRadius::same(MD)
    }
}

/// Load Segoe UI from the Windows system fonts when available so typography is
/// crisp and native. Proprietary fonts are not redistributed — only read locally.
pub fn install_fonts(ctx: &egui::Context) {
    let candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            ctx.add_font(egui::FontInsert {
                name: "Segoe UI".to_owned(),
                data: egui::FontData::from_owned(bytes),
                families: vec![egui::InsertFontFamily {
                    family: egui::FontFamily::Proportional,
                    priority: egui::FontPriority::Highest,
                }],
            });
            break;
        }
    }
}

/// Shared visual style configuration for the application.
///
/// Configured once at startup and applied globally. The application forces a
/// single light theme regardless of the Windows system theme so text is always
/// dark-on-light and readable.
pub fn configure_style(ctx: &egui::Context) {
    use palette as p;

    ctx.set_theme(egui::ThemePreference::Light);

    let mut style = (*ctx.style_of(egui::Theme::Light)).clone();

    // Typography ramp.
    style
        .text_styles
        .insert(egui::TextStyle::Heading, text::title());
    style
        .text_styles
        .insert(egui::TextStyle::Body, text::body());
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, text::mono());
    style
        .text_styles
        .insert(egui::TextStyle::Small, text::small());
    style
        .text_styles
        .insert(egui::TextStyle::Button, text::body());

    // Spacing (4px grid).
    style.spacing.item_spacing = egui::vec2(space::SP2, space::SP1 + 2.0);
    style.spacing.window_margin = egui::Margin::symmetric(space::M4, space::M4);
    style.spacing.button_padding = egui::vec2(space::SP3, space::SP2);
    style.spacing.indent = space::SP4;
    style.spacing.interact_size = egui::vec2(100.0, 32.0);

    // Corner radius.
    let radius = radius::md();
    style.visuals.window_corner_radius = radius;
    style.visuals.menu_corner_radius = radius;

    // Surfaces and text.
    let visuals = &mut style.visuals;
    visuals.dark_mode = false;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(p::TEXT_MUTED);
    visuals.panel_fill = p::SURFACE;
    visuals.window_fill = p::SURFACE;
    visuals.extreme_bg_color = p::SURFACE;
    visuals.text_edit_bg_color = Some(p::SURFACE);
    visuals.faint_bg_color = p::CANVAS;
    visuals.code_bg_color = p::NEUTRAL_BG;
    visuals.window_stroke = egui::Stroke::new(1.0, p::BORDER);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.warn_fg_color = p::WARNING;
    visuals.error_fg_color = p::ERROR;
    visuals.hyperlink_color = p::ACCENT;

    // Selection.
    visuals.selection.bg_fill = p::SELECTION;
    visuals.selection.stroke = egui::Stroke::new(1.0, p::ACCENT);

    // Text cursor.
    visuals.text_cursor.stroke = egui::Stroke::new(1.5, p::ACCENT);

    // Widget states: readable dark text on light fills, visible accent focus.
    let w = &mut visuals.widgets;

    w.noninteractive.bg_fill = p::SURFACE;
    w.noninteractive.weak_bg_fill = p::CANVAS;
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0, p::CONTROL_BORDER);
    w.noninteractive.corner_radius = radius::sm();
    w.noninteractive.expansion = 0.0;

    w.inactive.bg_fill = p::SURFACE;
    w.inactive.weak_bg_fill = p::SURFACE;
    w.inactive.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.inactive.bg_stroke = egui::Stroke::new(1.0, p::CONTROL_BORDER);
    w.inactive.corner_radius = radius::sm();
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = p::HOVER;
    w.hovered.weak_bg_fill = p::HOVER;
    w.hovered.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.hovered.bg_stroke = egui::Stroke::new(1.0, p::ACCENT);
    w.hovered.corner_radius = radius::sm();
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p::SELECTION;
    w.active.weak_bg_fill = p::SELECTION;
    w.active.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.active.bg_stroke = egui::Stroke::new(2.0, p::FOCUS);
    w.active.corner_radius = radius::sm();
    w.active.expansion = 0.0;

    w.open.bg_fill = p::SELECTION;
    w.open.weak_bg_fill = p::SELECTION;
    w.open.fg_stroke = egui::Stroke::new(1.0, p::TEXT);
    w.open.bg_stroke = egui::Stroke::new(1.0, p::ACCENT);
    w.open.corner_radius = radius::sm();
    w.open.expansion = 0.0;

    let disabled = &mut style.visuals.widgets.noninteractive;
    let _ = disabled; // disabled state uses noninteractive with muted colors below

    // Apply the same light style to both stored themes so a stray theme switch
    // can never reintroduce the dark rendering.
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style_of(egui::Theme::Dark, style);
}

/// Semantic color helpers derived from the active (light) theme.
#[derive(Copy, Clone, Debug)]
pub struct ThemeColors {
    pub background: egui::Color32,
    pub canvas: egui::Color32,
    pub surface: egui::Color32,
    pub sidebar: egui::Color32,
    pub panel_background: egui::Color32,
    pub text: egui::Color32,
    pub text_secondary: egui::Color32,
    pub text_muted: egui::Color32,
    pub border: egui::Color32,
    pub control_border: egui::Color32,
    pub accent: egui::Color32,
    pub accent_hover: egui::Color32,
    pub selection: egui::Color32,
    pub hover: egui::Color32,
    pub focus: egui::Color32,
    pub success: egui::Color32,
    pub warning: egui::Color32,
    pub error: egui::Color32,
    pub uncertain: egui::Color32,
}

impl ThemeColors {
    /// Returns the centralized light palette. The application forces light mode,
    /// so the palette is returned directly rather than inferred from the style.
    pub fn from_style(_style: &egui::Style) -> Self {
        use palette as p;
        Self {
            background: p::SURFACE,
            canvas: p::CANVAS,
            surface: p::SURFACE,
            sidebar: p::SIDEBAR,
            panel_background: p::SURFACE,
            text: p::TEXT,
            text_secondary: p::TEXT_SECONDARY,
            text_muted: p::TEXT_MUTED,
            border: p::BORDER,
            control_border: p::CONTROL_BORDER,
            accent: p::ACCENT,
            accent_hover: p::ACCENT_HOVER,
            selection: p::SELECTION,
            hover: p::HOVER,
            focus: p::FOCUS,
            success: p::SUCCESS,
            warning: p::WARNING,
            error: p::ERROR,
            uncertain: p::UNCERTAIN,
        }
    }
}

/// Reusable presentation helpers. Screens must use these instead of ad-hoc frames.
pub mod helpers {
    use super::*;

    /// Primary action button: accent fill with white text.
    pub fn primary_button(label: &str) -> egui::Button<'static> {
        egui::Button::new(egui::RichText::new(label.to_string()).color(egui::Color32::WHITE))
            .fill(palette::ACCENT)
            .stroke(egui::Stroke::new(1.0, palette::ACCENT))
    }

    /// Secondary button: white fill with a control border.
    pub fn secondary_button(label: &str) -> egui::Button<'static> {
        egui::Button::new(label.to_string())
            .fill(palette::SURFACE)
            .stroke(egui::Stroke::new(1.0, palette::CONTROL_BORDER))
    }

    /// Ghost button: transparent fill, muted text.
    pub fn ghost_button(label: &str) -> egui::Button<'static> {
        egui::Button::new(egui::RichText::new(label.to_string()).color(palette::TEXT_SECONDARY))
            .fill(egui::Color32::TRANSPARENT)
            .stroke(egui::Stroke::NONE)
    }

    /// A bordered surface container (white fill, subtle border, 6px radius).
    pub fn surface(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::new()
            .fill(palette::SURFACE)
            .stroke(egui::Stroke::new(1.0, palette::BORDER))
            .corner_radius(radius::md())
            .inner_margin(egui::Margin::symmetric(space::M4, space::M3))
            .show(ui, |ui| add(ui));
    }

    /// Compact inline statistic: small label above a value with an optional hint.
    /// Replaces oversized summary cards to preserve table space.
    pub fn stat(ui: &mut egui::Ui, value: &str, label: &str, color: egui::Color32) {
        let colors = ThemeColors::from_style(ui.style());
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(value).size(20.0).strong().color(color));
            ui.label(
                egui::RichText::new(label)
                    .size(11.0)
                    .color(colors.text_muted),
            );
        });
    }

    /// Compact summary card (transitional; prefer `stat` for dense layouts).
    pub fn summary_card(ui: &mut egui::Ui, title: &str, value: &str, subtitle: Option<&str>) {
        let colors = ThemeColors::from_style(ui.style());
        egui::Frame::new()
            .fill(colors.surface)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(radius::md())
            .inner_margin(egui::Margin::symmetric(space::M4, space::M3))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .size(text::SMALL)
                            .color(colors.text_muted),
                    );
                    ui.add_space(space::SP1);
                    ui.label(
                        egui::RichText::new(value)
                            .size(22.0)
                            .strong()
                            .color(colors.text),
                    );
                    if let Some(sub) = subtitle {
                        ui.label(
                            egui::RichText::new(sub)
                                .size(text::MICRO)
                                .color(colors.text_muted),
                        );
                    }
                });
            });
    }

    /// A compact colored statistic with a count and label, fixed min width.
    pub fn stat_wide(ui: &mut egui::Ui, value: &str, label: &str, color: egui::Color32) {
        ui.set_min_width(96.0);
        stat(ui, value, label, color);
    }

    /// Render a status badge with color coding (color + label, never color alone).
    pub fn status_badge(ui: &mut egui::Ui, text: &str, kind: StatusKind) {
        let (bg, fg) = match kind {
            StatusKind::Success => (palette::SUCCESS_BG, palette::SUCCESS),
            StatusKind::Warning => (palette::WARNING_BG, palette::WARNING),
            StatusKind::Error => (palette::ERROR_BG, palette::ERROR),
            StatusKind::Info => (palette::INFO_BG, palette::ACCENT),
            StatusKind::Neutral => (palette::NEUTRAL_BG, palette::TEXT_SECONDARY),
        };

        egui::Frame::new()
            .fill(bg)
            .corner_radius(radius::sm())
            .inner_margin(egui::Margin::symmetric(space::M2, space::M1))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(text).size(12.0).strong().color(fg));
            });
    }

    /// Render a section heading with consistent styling.
    pub fn section_heading(ui: &mut egui::Ui, text: &str) {
        let colors = ThemeColors::from_style(ui.style());
        ui.add_space(space::SP1);
        ui.label(
            egui::RichText::new(text)
                .size(text::SECTION)
                .strong()
                .color(colors.text),
        );
        ui.add_space(space::SP2);
    }

    /// Render a page title with description.
    pub fn page_header(ui: &mut egui::Ui, title: &str, description: &str) {
        let colors = ThemeColors::from_style(ui.style());
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(text::TITLE)
                    .strong()
                    .color(colors.text),
            );
            ui.add_space(space::SP1);
            ui.label(
                egui::RichText::new(description)
                    .size(text::BODY)
                    .color(colors.text_secondary),
            );
        });
        ui.add_space(space::SP4);
    }

    /// Render a page header with right-aligned action widgets.
    pub fn page_header_actions(
        ui: &mut egui::Ui,
        title: &str,
        description: &str,
        actions: impl FnOnce(&mut egui::Ui),
    ) {
        let colors = ThemeColors::from_style(ui.style());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(text::TITLE)
                        .strong()
                        .color(colors.text),
                );
                ui.add_space(space::SP1);
                ui.label(
                    egui::RichText::new(description)
                        .size(text::BODY)
                        .color(colors.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                actions(ui);
            });
        });
        ui.add_space(space::SP4);
    }

    /// Render a key-value pair with proper text wrapping and optional monospace.
    pub fn key_value_row(ui: &mut egui::Ui, key: &str, value: &str, monospace: bool) {
        let colors = ThemeColors::from_style(ui.style());
        ui.horizontal(|ui| {
            ui.set_min_width(160.0);
            ui.label(
                egui::RichText::new(key)
                    .size(text::BODY)
                    .color(colors.text_secondary),
            );
            ui.add_space(space::SP3);
            if monospace {
                ui.monospace(
                    egui::RichText::new(value)
                        .size(text::MONO)
                        .color(colors.text),
                );
            } else {
                ui.label(
                    egui::RichText::new(value)
                        .size(text::BODY)
                        .color(colors.text),
                );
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

    /// Render a clickable navigation item with a left selection indicator.
    pub fn nav_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
        let colors = ThemeColors::from_style(ui.style());
        let response =
            ui.allocate_response(egui::vec2(ui.available_width(), 36.0), egui::Sense::click());

        let bg = if selected {
            colors.selection
        } else if response.hovered() {
            colors.hover
        } else {
            egui::Color32::TRANSPARENT
        };

        if bg != egui::Color32::TRANSPARENT {
            ui.painter().rect_filled(response.rect, radius::sm(), bg);
        }

        // Left accent indicator for the selected item.
        if selected {
            let bar = egui::Rect::from_min_size(
                response.rect.left_top(),
                egui::vec2(3.0, response.rect.height()),
            );
            ui.painter().rect_filled(bar, radius::sm(), colors.accent);
        }

        let text_pos = response.rect.left_top() + egui::vec2(space::SP4, 9.0);
        ui.painter().text(
            text_pos,
            egui::Align2::LEFT_TOP,
            label,
            text::body(),
            if selected { colors.accent } else { colors.text },
        );

        response
    }

    pub fn nav_item_small(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
        let colors = ThemeColors::from_style(ui.style());
        let response = ui.allocate_response(
            egui::vec2(ui.available_width().min(140.0), 32.0),
            egui::Sense::click(),
        );

        let bg = if selected {
            colors.selection
        } else if response.hovered() {
            colors.hover
        } else {
            egui::Color32::TRANSPARENT
        };

        if bg != egui::Color32::TRANSPARENT {
            ui.painter().rect_filled(response.rect, radius::sm(), bg);
        }

        if selected {
            ui.painter().rect_stroke(
                response.rect,
                radius::sm(),
                egui::Stroke::new(1.5, colors.accent),
                egui::StrokeKind::Inside,
            );
        }

        let text_pos = response.rect.center();
        ui.painter().text(
            text_pos,
            egui::Align2::CENTER_CENTER,
            label,
            text::small(),
            if selected { colors.accent } else { colors.text },
        );

        response
    }

    /// A centered empty-state block with a title, description and optional action.
    pub fn empty_state(
        ui: &mut egui::Ui,
        title: &str,
        description: &str,
        action: Option<(&str, &mut dyn FnMut())>,
    ) {
        let colors = ThemeColors::from_style(ui.style());
        ui.vertical_centered(|ui| {
            ui.add_space(space::SP8);
            ui.label(
                egui::RichText::new(title)
                    .size(text::SUBTITLE)
                    .strong()
                    .color(colors.text),
            );
            ui.add_space(space::SP2);
            ui.label(
                egui::RichText::new(description)
                    .size(text::BODY)
                    .color(colors.text_secondary),
            );
            if let Some((label, cb)) = action {
                ui.add_space(space::SP4);
                if ui.add(primary_button(label)).clicked() {
                    cb();
                }
            }
        });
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
pub const SIDEBAR_WIDTH: f32 = 208.0;
pub const SIDEBAR_MIN_WIDTH: f32 = 180.0;
pub const SIDEBAR_MAX_WIDTH: f32 = 220.0;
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
