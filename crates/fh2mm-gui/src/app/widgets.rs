use super::theme::play_color;
use super::*;

// Reusable draw helpers.

/// Small pill with a colored dot, used for the deployment status.
pub(in crate::app) fn status_pill(ui: &mut egui::Ui, dot: Color32, text: &str, tooltip: &str) {
    let response = egui::Frame::NONE
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.colored_label(dot, "●");
                ui.label(RichText::new(text).size(13.0));
            });
        })
        .response;
    response.on_hover_text(tooltip);
}

/// Fixed-size text button used by the per-mod action column.
pub(in crate::app) fn action_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(label)
        .small()
        .min_size(egui::vec2(58.0, 20.0))
}

/// Compact button that removes a mod from the profile.
pub(in crate::app) fn remove_button() -> egui::Button<'static> {
    egui::Button::new("✕")
        .small()
        .min_size(egui::vec2(26.0, 20.0))
}

/// Allocates a fixed-width table cell with vertically centered contents.
pub(in crate::app) fn mod_cell<R>(
    ui: &mut egui::Ui,
    width: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 22.0),
        egui::Layout::left_to_right(egui::Align::Center),
        add_contents,
    )
    .inner
}

/// Modern on/off switch. Returns a response that reports changes.
pub(in crate::app) fn toggle_switch(
    ui: &mut egui::Ui,
    on: &mut bool,
    enabled: bool,
) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(
        egui::vec2(36.0, 20.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let progress = ui.ctx().animate_bool(response.id, *on);
    let mut track = if *on {
        play_color()
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    if !enabled {
        track = ui.visuals().disable(track);
    }
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same((rect.height() / 2.0) as u8),
        track,
    );
    let radius = rect.height() / 2.0 - 3.0;
    let left = rect.left() + 3.0 + radius;
    let right = rect.right() - 3.0 - radius;
    let center_x = left + (right - left) * progress;
    ui.painter().circle_filled(
        egui::pos2(center_x, rect.center().y),
        radius,
        Color32::WHITE,
    );
    response
}
