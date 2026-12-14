use crate::app::theme::warn_color;
use crate::app::*;

impl App {
    pub(in crate::app) fn draw_snapshot_section(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        let busy = self.job.is_some() || self.pending.is_some() || self.dialog.is_some();
        ui.heading(self.t("profile.snapshot.title"));
        ui.label(RichText::new(self.t("profile.snapshot.help")).weak());
        ui.add_space(4.0);
        if self.profile_id.is_empty() {
            return;
        }
        if self.dirty {
            ui.colored_label(warn_color(), self.t("profile.snapshot.dirty"));
        }

        ui.horizontal(|ui| {
            ui.label(self.t("profile.snapshot.name"));
            let hint = self.t("profile.snapshot.name_hint");
            ui.add(
                egui::TextEdit::singleline(&mut self.snapshot_name)
                    .hint_text(hint)
                    .desired_width(280.0),
            );
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("profile.snapshot.save")))
                .clicked()
            {
                actions.push(Action::SaveSnapshot);
            }
        });

        if self.snapshots.is_empty() {
            ui.label(self.t("profile.snapshot.empty"));
        } else {
            let selected_text = self
                .snapshots
                .iter()
                .find(|info| info.id == self.snapshot_id)
                .map(|info| self.snapshot_label(info))
                .unwrap_or_else(|| self.t("profile.snapshot.none"));
            let load_label = self.t("profile.snapshot.load");
            let restore_label = self.t("profile.snapshot.restore");
            let has_selection = !self.snapshot_id.is_empty();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    egui::ComboBox::from_id_salt("selector-snapshot")
                        .selected_text(selected_text)
                        .width(420.0)
                        .show_ui(ui, |ui| {
                            for info in self.snapshots.iter().rev() {
                                let text = self.snapshot_label(info);
                                if ui
                                    .selectable_label(info.id == self.snapshot_id, text)
                                    .clicked()
                                {
                                    actions.push(Action::SelectSnapshot(info.id.clone()));
                                }
                            }
                        });
                });
                if ui
                    .add_enabled(!busy && has_selection, egui::Button::new(load_label))
                    .clicked()
                {
                    actions.push(Action::RequestLoadSnapshot);
                }
                if ui
                    .add_enabled(!busy, egui::Button::new(restore_label))
                    .clicked()
                {
                    actions.push(Action::RequestRestoreProfile);
                }
            });
        }

        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !busy,
                    egui::Button::new(self.t("profile.snapshot.load_file")),
                )
                .clicked()
            {
                actions.push(Action::BrowseProfileLoad);
            }
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("profile.export.button")))
                .clicked()
            {
                actions.push(Action::BrowseProfileExport);
            }
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("profile.import.button")))
                .clicked()
            {
                actions.push(Action::BrowseProfileImport);
            }
        });
    }
}
