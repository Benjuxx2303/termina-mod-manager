use super::*;

// Colors and the dark theme.

/// Applies the dark theme, spacing and text sizes used by the window.
pub fn install_theme(ctx: &egui::Context) {
    let accent = Color32::from_rgb(0xD0, 0x7A, 0x3C);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(0x13, 0x15, 0x19);
    visuals.window_fill = Color32::from_rgb(0x1B, 0x1E, 0x24);
    visuals.faint_bg_color = Color32::from_rgb(0x1F, 0x23, 0x2A);
    visuals.extreme_bg_color = Color32::from_rgb(0x0E, 0x10, 0x13);
    visuals.selection.bg_fill = accent.linear_multiply(0.55);
    visuals.selection.stroke = egui::Stroke::new(1.0, accent);
    visuals.hyperlink_color = accent;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widget.corner_radius = egui::CornerRadius::same(6);
    }
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x25, 0x2A, 0x32);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2E, 0x34, 0x3D);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x38, 0x3F, 0x49);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    ctx.set_style_of(egui::Theme::Dark, style);
}

pub(in crate::app) fn play_color() -> Color32 {
    Color32::from_rgb(0x4C, 0x8F, 0x5E)
}

pub(in crate::app) fn neutral_color() -> Color32 {
    Color32::from_rgb(0x8A, 0x92, 0x9E)
}

pub(in crate::app) fn ok_color() -> Color32 {
    Color32::from_rgb(0x74, 0xC6, 0x8C)
}

pub(in crate::app) fn warn_color() -> Color32 {
    Color32::from_rgb(0xE0, 0xC0, 0x60)
}

pub(in crate::app) fn error_color() -> Color32 {
    Color32::from_rgb(0xE0, 0x78, 0x78)
}
