use crate::app::labels::level_tag;
use crate::app::theme::{error_color, ok_color, warn_color};
use crate::app::*;

impl App {
    pub(in crate::app) fn draw_log_panel(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let title = self.t("activity.title");
        let clear_label = self.t("activity.clear");
        let empty = self.t("activity.empty");
        ui.horizontal(|ui| {
            ui.strong(title);
            if ui.button(clear_label).clicked() {
                actions.push(Action::ClearLogs);
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("registro-scroll")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.logs.is_empty() {
                    ui.label(empty);
                    return;
                }
                for entry in &self.logs {
                    let color = match entry.level {
                        Level::Info => ui.visuals().text_color(),
                        Level::Ok => ok_color(),
                        Level::Warn => warn_color(),
                        Level::Error => error_color(),
                    };
                    let text = self.tf(
                        "common.log_line",
                        &[
                            (
                                "level",
                                level_tag(&self.translator, entry.level).to_string(),
                            ),
                            ("text", entry.text.clone()),
                        ],
                    );
                    ui.label(RichText::new(text).color(color));
                }
            });
    }

    pub(in crate::app) fn draw_error_banner(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        let Some(message) = &self.error else {
            return;
        };
        let rendered = self.tf("common.error_message", &[("message", message.clone())]);
        let close_label = self.t("common.close");
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(error_color(), rendered);
            if ui.button(close_label).clicked() {
                actions.push(Action::ClearError);
            }
        });
    }
}
