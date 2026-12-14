use crate::app::labels::{files_label, kind_label};
use crate::app::theme::warn_color;
use crate::app::widgets::{action_button, mod_cell, remove_button, toggle_switch};
use crate::app::*;

impl App {
    pub(in crate::app) fn draw_mods_page(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        hovering: bool,
    ) {
        let profile_name = self.profile_display_name();
        let enabled = self.rows.iter().filter(|row| row.enabled).count();
        let total = self.rows.len();
        let busy = self.job.is_some() || self.pending.is_some();

        ui.horizontal(|ui| {
            ui.heading(self.tf("profile.mods.heading", &[("name", profile_name.clone())]));
            ui.label(
                RichText::new(self.tf(
                    "profile.mods.count",
                    &[
                        ("enabled", enabled.to_string()),
                        ("total", total.to_string()),
                    ],
                ))
                .weak(),
            );
        });
        ui.label(self.t("profile.mods.hint"));
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("mod.import.browse")))
                .clicked()
            {
                actions.push(Action::BrowseModFiles);
            }
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("deploy.button")))
                .clicked()
            {
                actions.push(Action::Start(Box::new(JobInput {
                    job: Job::Deploy,
                    import_path: None,
                    profile_id: None,
                })));
            }
            if let Some(job) = &self.job {
                ui.spinner();
                ui.label(RichText::new(&job.label).weak());
            }
        });
        ui.add_space(6.0);

        self.draw_mods_section(ui, actions);

        ui.add_space(6.0);
        self.draw_conflicts_section(ui);
        ui.add_space(4.0);
        self.draw_import_section(ui, hovering);
        ui.add_space(6.0);
    }

    pub(in crate::app) fn draw_mods_section(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        if self.rows.is_empty() {
            ui.label(RichText::new(self.t("profile.mods.empty_gui")).weak());
            return;
        }

        let busy = self.job.is_some();
        let actions_busy = busy || self.pending.is_some() || self.dialog.is_some();
        let remove_label = self.t("profile.mods.remove");
        let hint = self.t("profile.mods.hint");
        let open_label = self.t("mod.open_folder");
        let export_label = self.t("mod.export");
        let delete_label = self.t("mod.delete");
        let open_action = self.t("mod.action.open");
        let export_action = self.t("mod.action.export");
        let delete_action = self.t("mod.action.delete");

        // Column widths. The name column takes the remaining space so every
        // row stays aligned like a table.
        const DRAG_W: f32 = 18.0;
        const SWITCH_W: f32 = 44.0;
        const KIND_W: f32 = 64.0;
        const FILES_W: f32 = 76.0;
        const ACTIONS_W: f32 = 248.0;
        const ACTION_GAP: f32 = 14.0;
        const GAP: f32 = 6.0;
        const MARGIN: f32 = 10.0;
        let fixed = 2.0 * MARGIN + DRAG_W + SWITCH_W + KIND_W + FILES_W + ACTIONS_W + 5.0 * GAP;
        // Leave a little slack so the action column does not touch the scroll bar.
        let name_w = (ui.available_width() - fixed - 12.0).max(120.0);

        let header = |ui: &mut egui::Ui, text: String, width: f32| {
            mod_cell(ui, width, |ui| {
                ui.label(RichText::new(text).small().weak());
            });
        };

        ui.horizontal(|ui| {
            // The gaps are written out cell by cell, so do not add the default ones.
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(MARGIN);
            mod_cell(ui, DRAG_W, |_ui| {});
            ui.add_space(GAP);
            header(ui, self.t("profile.mods.column.active"), SWITCH_W);
            ui.add_space(GAP);
            header(ui, self.t("profile.mods.column.mod"), name_w);
            ui.add_space(GAP);
            header(ui, self.t("profile.mods.column.type"), KIND_W);
            ui.add_space(GAP);
            header(ui, self.t("profile.mods.column.files"), FILES_W);
            ui.add_space(GAP);
            header(ui, self.t("profile.mods.column.actions"), ACTIONS_W);
        });
        ui.separator();

        let mut moved: Option<(usize, usize)> = None;
        // Profile mods come first, followed by installed mods that are not in
        // the profile. Only profile rows can receive reorders.
        let profile_rows = self.rows.iter().filter(|row| row.in_profile).count();

        for (index, row) in self.rows.iter().enumerate() {
            let name = if row.missing {
                self.tf("profile.mods.missing_row", &[("name", row.name.clone())])
            } else {
                row.name.clone()
            };
            let mut name_text = RichText::new(name).size(14.0);
            if row.missing {
                name_text = name_text.color(warn_color());
            } else if !row.enabled {
                name_text = name_text.weak();
            }
            let kind = kind_label(&self.translator, row.kind);
            let files = files_label(&self.translator, row.files);

            let mut remove_id: Option<(String, String)> = None;
            let mut row_action: Option<Action> = None;
            // Rows share the panel background; the separators below give the
            // table its structure without zebra stripes. The explicit fill
            // also stops the drop zone from painting a lighter background.
            let frame = egui::Frame::NONE
                .fill(ui.visuals().panel_fill)
                .inner_margin(egui::Margin::symmetric(10, 5));
            let (_, dropped) = ui.dnd_drop_zone::<usize, _>(frame, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    mod_cell(ui, DRAG_W, |ui| {
                        if row.in_profile {
                            // Only the handle is draggable, so clicks on the toggle
                            // and the buttons do not start a drag.
                            ui.dnd_drag_source(
                                egui::Id::unique(("mod-drag", row.id.clone())),
                                index,
                                |ui| {
                                    ui.label(RichText::new("≡").weak())
                                        .on_hover_text(hint.clone());
                                },
                            );
                        }
                    });
                    ui.add_space(GAP);
                    mod_cell(ui, SWITCH_W, |ui| {
                        let mut enabled = row.enabled;
                        if toggle_switch(ui, &mut enabled, !busy).changed() {
                            if row.in_profile {
                                actions.push(Action::ToggleMod {
                                    id: row.id.clone(),
                                    enabled,
                                });
                            } else if enabled {
                                // Turning on an installed mod adds it to the profile.
                                actions.push(Action::AddMod(row.id.clone()));
                            }
                        }
                    });
                    ui.add_space(GAP);
                    mod_cell(ui, name_w, |ui| {
                        ui.add(egui::Label::new(name_text).truncate());
                    });
                    ui.add_space(GAP);
                    mod_cell(ui, KIND_W, |ui| {
                        ui.label(RichText::new(kind).small().weak());
                    });
                    ui.add_space(GAP);
                    mod_cell(ui, FILES_W, |ui| {
                        ui.label(RichText::new(files).small().weak());
                    });
                    ui.add_space(GAP);
                    mod_cell(ui, ACTIONS_W, |ui| {
                        ui.spacing_mut().item_spacing.x = ACTION_GAP;
                        if !row.missing {
                            if ui
                                .add_enabled(!actions_busy, action_button(&open_action))
                                .on_hover_text(open_label.clone())
                                .clicked()
                            {
                                row_action = Some(Action::OpenMod(row.id.clone()));
                            }
                            if ui
                                .add_enabled(!actions_busy, action_button(&export_action))
                                .on_hover_text(export_label.clone())
                                .clicked()
                            {
                                row_action = Some(Action::ExportMod(row.id.clone()));
                            }
                            if ui
                                .add_enabled(!actions_busy, action_button(&delete_action))
                                .on_hover_text(delete_label.clone())
                                .clicked()
                            {
                                row_action = Some(Action::RequestDeleteMod {
                                    id: row.id.clone(),
                                    name: row.name.clone(),
                                });
                            }
                        }
                        if row.in_profile
                            && ui
                                .add_enabled(!busy, remove_button())
                                .on_hover_text(remove_label.clone())
                                .clicked()
                        {
                            remove_id = Some((row.id.clone(), row.name.clone()));
                        }
                    });
                });
            });
            if let Some((id, name)) = remove_id {
                actions.push(Action::RequestRemoveMod { id, name });
            }
            if let Some(action) = row_action {
                actions.push(action);
            }
            if let Some(from) = dropped
                && index < profile_rows
            {
                moved = Some((*from, index));
            }
            ui.separator();
        }

        if let Some((from, to)) = moved
            && from != to
            && let Some(row) = self.rows.get(from)
        {
            actions.push(Action::MoveMod {
                id: row.id.clone(),
                position: to + 1,
            });
        }
    }

    pub(in crate::app) fn draw_import_section(&mut self, ui: &mut egui::Ui, hovering: bool) {
        let drop_hint = self.t("mod.import.drop_hint");
        let hint = self.t("mod.import.hint");
        let queued = if self.import_queue.is_empty() {
            None
        } else {
            Some(self.tf(
                "mod.import.queued",
                &[("count", self.import_queue.len().to_string())],
            ))
        };

        let mut frame = egui::Frame::NONE
            .stroke(egui::Stroke::new(
                1.0,
                ui.visuals().widgets.inactive.bg_stroke.color,
            ))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(16, 14));
        if hovering {
            frame = frame
                .fill(ui.visuals().selection.bg_fill.linear_multiply(0.25))
                .stroke(egui::Stroke::new(1.0, ui.visuals().selection.stroke.color));
        }
        frame.show(ui, |ui| {
            ui.label(RichText::new(if hovering { drop_hint } else { hint }).weak());
            if let Some(text) = queued {
                ui.label(RichText::new(text).weak());
            }
        });
    }
}
