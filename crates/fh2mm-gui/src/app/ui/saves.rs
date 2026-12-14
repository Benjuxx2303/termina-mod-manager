use fh2mm_core::saveset::SaveSet;

use crate::app::labels::switch_mode_label;
use crate::app::savesets::derive_saveset_form;
use crate::app::theme::{play_color, warn_color};
use crate::app::widgets::{action_button, status_pill};
use crate::app::*;

impl App {
    pub(in crate::app) fn draw_saveset_section(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        ui.heading(self.t("saveset.title"));
        ui.label(RichText::new(self.t("saveset.help")).weak());
        ui.add_space(4.0);

        let busy = self.job.is_some()
            || self.pending.is_some()
            || self.dialog.is_some()
            || self.saveset_form.is_some();
        let active = self
            .current
            .as_ref()
            .and_then(|instance| instance.active_save_set.clone());
        let mode = self
            .current
            .as_ref()
            .map(|instance| instance.profile_switch_saves)
            .unwrap_or_default();

        self.draw_saveset_header(ui, actions, busy, active.as_deref(), mode);
        ui.add_space(8.0);

        let left_w = (ui.available_width() * 0.32).clamp(240.0, 320.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                self.draw_saveset_list(ui, actions, busy, active.as_deref());
            });
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                self.draw_saveset_detail(ui, actions, busy, active.as_deref());
            });
        });
    }

    fn draw_saveset_header(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        busy: bool,
        active: Option<&str>,
        mode: ProfileSwitchSaves,
    ) {
        match active {
            Some(id) => {
                let name = self
                    .save_sets
                    .iter()
                    .find(|set| set.id == id)
                    .map(|set| set.name.clone())
                    .unwrap_or_else(|| id.to_string());
                let text = self.tf(
                    "saveset.active_label",
                    &[("name", name), ("id", id.to_string())],
                );
                ui.label(text);
            }
            None => {
                ui.label(RichText::new(self.t("saveset.not_adopted")).weak());
                if ui
                    .add_enabled(!busy, egui::Button::new(self.t("saveset.adopt")))
                    .clicked()
                {
                    actions.push(Action::AdoptSaves);
                }
            }
        }

        ui.horizontal(|ui| {
            ui.label(self.t("saveset.switch_mode.label"));
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("saveset-switch-mode")
                    .selected_text(switch_mode_label(&self.translator, mode))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                mode == ProfileSwitchSaves::Keep,
                                self.t("saveset.switch_mode.keep"),
                            )
                            .clicked()
                            && mode != ProfileSwitchSaves::Keep
                        {
                            actions.push(Action::SetSwitchMode(ProfileSwitchSaves::Keep));
                        }
                        if ui
                            .selectable_label(
                                mode == ProfileSwitchSaves::FollowProfile,
                                self.t("saveset.switch_mode.follow_profile"),
                            )
                            .clicked()
                            && mode != ProfileSwitchSaves::FollowProfile
                        {
                            // Enabling this can load the wrong save, so it is
                            // confirmed explicitly.
                            actions.push(Action::RequestFollowProfile);
                        }
                    });
            });
        });
    }

    fn draw_saveset_list(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        busy: bool,
        active: Option<&str>,
    ) {
        ui.strong(self.t("saveset.list.heading"));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("saveset.new")))
                .clicked()
            {
                actions.push(Action::ShowSaveSetForm(SaveSetFormKind::Create));
            }
            if ui
                .add_enabled(
                    !busy && !self.save_set_id.is_empty(),
                    egui::Button::new(self.t("saveset.clone")),
                )
                .clicked()
            {
                actions.push(Action::ShowSaveSetForm(SaveSetFormKind::Clone));
            }
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("saveset.import.button")))
                .clicked()
            {
                actions.push(Action::BrowseSaveSetImport);
            }
        });
        ui.add_space(6.0);

        if self.save_sets.is_empty() {
            ui.label(RichText::new(self.t("saveset.empty")).weak());
            return;
        }

        for set in &self.save_sets {
            let is_active = active == Some(set.id.as_str());
            let selected = self.save_set_id == set.id;
            if saveset_row(ui, set, is_active, selected).clicked() {
                actions.push(Action::SelectSaveSet(set.id.clone()));
            }
            ui.add_space(2.0);
        }
    }

    fn draw_saveset_detail(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        busy: bool,
        active: Option<&str>,
    ) {
        let set = self
            .save_sets
            .iter()
            .find(|set| set.id == self.save_set_id)
            .cloned();
        let Some(set) = set else {
            ui.label(RichText::new(self.t("saveset.detail.empty")).weak());
            return;
        };
        let is_active = active == Some(set.id.as_str());

        egui::Frame::NONE
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(8)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.heading(&set.name);
                    if is_active {
                        let tooltip = self.tf(
                            "saveset.active_label",
                            &[("name", set.name.clone()), ("id", set.id.clone())],
                        );
                        status_pill(ui, play_color(), &self.t("saveset.active_badge"), &tooltip);
                    }
                });
                ui.label(RichText::new(&set.id).small().weak());
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !busy && !is_active,
                            egui::Button::new(self.t("saveset.activate")),
                        )
                        .clicked()
                    {
                        actions.push(Action::ActivateSaveSet(set.id.clone()));
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new(self.t("saveset.open")))
                        .clicked()
                    {
                        actions.push(Action::OpenSaveSet(set.id.clone()));
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new(self.t("saveset.export.button")))
                        .clicked()
                    {
                        actions.push(Action::ExportSaveSet);
                    }
                });

                ui.separator();
                self.draw_saveset_backups(ui, actions, busy);
                ui.separator();
                self.draw_saveset_profile(ui, actions, busy, &set);
                ui.separator();
                self.draw_saveset_maintenance(ui, actions, busy, &set, is_active, active.is_some());
            });
    }

    fn draw_saveset_backups(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, busy: bool) {
        ui.horizontal(|ui| {
            ui.strong(self.t("saveset.section.backups"));
            if ui
                .add_enabled(
                    !busy && !self.save_set_id.is_empty(),
                    egui::Button::new(self.t("saveset.backup.button")),
                )
                .clicked()
            {
                actions.push(Action::BackupSaveSet);
            }
        });
        if self.save_backups.is_empty() {
            ui.label(RichText::new(self.t("saveset.backup.empty_list")).weak());
            return;
        }

        let restore_label = self.t("saveset.restore.short");
        for backup in &self.save_backups {
            ui.horizontal(|ui| {
                let text = self.tf(
                    "saveset.backup.item",
                    &[
                        ("id", backup.id.clone()),
                        ("files", backup.files.to_string()),
                    ],
                );
                ui.label(text);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!busy, action_button(&restore_label))
                        .clicked()
                    {
                        actions.push(Action::RequestRestoreBackup(backup.id.clone()));
                    }
                });
            });
            ui.separator();
        }
    }

    fn draw_saveset_profile(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        busy: bool,
        set: &SaveSet,
    ) {
        ui.strong(self.t("saveset.section.profile"));
        let Some(profile) = self
            .profiles
            .iter()
            .find(|profile| profile.id == self.profile_id)
        else {
            ui.label(RichText::new(self.t("saveset.detail.empty")).weak());
            return;
        };
        let link = profile.save_set.clone();
        let link_text = match &link {
            Some(id) => self.tf("saveset.profile_link.on", &[("id", id.clone())]),
            None => self.t("saveset.profile_link.off").to_string(),
        };
        let already = link.as_deref() == Some(set.id.as_str());
        ui.horizontal_wrapped(|ui| {
            ui.label(link_text);
            if ui
                .add_enabled(
                    !busy && !already,
                    egui::Button::new(self.t("saveset.profile_link.set")),
                )
                .on_disabled_hover_text(self.t("saveset.profile_link.already"))
                .clicked()
            {
                actions.push(Action::RequestLinkProfileSaveSet(set.id.clone()));
            }
            if ui
                .add_enabled(
                    !busy && link.is_some(),
                    egui::Button::new(self.t("saveset.profile_link.clear")),
                )
                .clicked()
            {
                actions.push(Action::ClearProfileSaveSet);
            }
        });
    }

    fn draw_saveset_maintenance(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        busy: bool,
        set: &SaveSet,
        is_active: bool,
        adopted: bool,
    ) {
        ui.strong(self.t("saveset.section.maintenance"));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("saveset.rename")))
                .clicked()
            {
                actions.push(Action::ShowSaveSetForm(SaveSetFormKind::Rename));
            }

            let delete = ui.add_enabled(
                !busy && !is_active,
                egui::Button::new(self.t("saveset.delete")),
            );
            let delete = if is_active {
                delete.on_disabled_hover_text(self.t("saveset.delete.active_hint"))
            } else {
                delete
            };
            if delete.clicked() {
                actions.push(Action::RequestDeleteSaveSet(set.id.clone()));
            }

            if adopted
                && ui
                    .add_enabled(!busy, egui::Button::new(self.t("saveset.detach")))
                    .clicked()
            {
                actions.push(Action::RequestDetachSaves);
            }
        });
    }

    pub(in crate::app) fn draw_saveset_form(
        &mut self,
        ctx: &egui::Context,
        actions: &mut Vec<Action>,
    ) {
        let Some(mut form) = self.saveset_form.take() else {
            return;
        };
        let title = match form.kind {
            SaveSetFormKind::Create => self.t("saveset.form.new"),
            SaveSetFormKind::Clone => self.t("saveset.form.clone"),
            SaveSetFormKind::Rename => self.t("saveset.form.rename"),
        };
        let confirm_label = match form.kind {
            SaveSetFormKind::Create => self.t("saveset.form.create"),
            SaveSetFormKind::Clone => self.t("saveset.clone"),
            SaveSetFormKind::Rename => self.t("saveset.rename"),
        };
        let cancel_label = self.t("common.cancel");
        let name_label = self.t("common.name");
        let sets = self.save_sets.clone();
        let source = sets.iter().find(|set| set.id == form.set_id).cloned();
        let subtitle = match form.kind {
            SaveSetFormKind::Clone => source.as_ref().map(|set| {
                self.tf(
                    "saveset.form.clone_source",
                    &[("name", set.name.clone()), ("id", set.id.clone())],
                )
            }),
            SaveSetFormKind::Rename => {
                Some(self.tf("saveset.form.rename_id", &[("id", form.set_id.clone())]))
            }
            SaveSetFormKind::Create => None,
        };
        let fallback = if form.kind == SaveSetFormKind::Clone {
            source
                .as_ref()
                .map(|set| self.tf("saveset.clone_default_name", &[("name", set.name.clone())]))
        } else {
            None
        };

        let mut outcome = None;
        let mut valid = false;
        egui::Modal::new(egui::Id::unique("saveset-form")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.heading(title);
            if let Some(text) = &subtitle {
                ui.label(RichText::new(text).weak());
            }
            ui.add_space(6.0);
            ui.label(name_label);
            let response = ui.add(
                egui::TextEdit::singleline(&mut form.name)
                    .hint_text(self.t("saveset.form.hint_name"))
                    .desired_width(f32::INFINITY),
            );
            if !form.focus_set {
                response.request_focus();
                form.focus_set = true;
            }

            let typed = form.name.trim();
            let validation = if typed.is_empty() {
                Some("saveset.form.name_required")
            } else {
                match form.kind {
                    SaveSetFormKind::Create => derive_saveset_form(typed, None, &sets).err(),
                    SaveSetFormKind::Clone => {
                        derive_saveset_form(typed, fallback.as_deref(), &sets).err()
                    }
                    SaveSetFormKind::Rename => None,
                }
            };
            if let Some(key) = validation {
                ui.colored_label(warn_color(), self.t(key));
            }
            valid = validation.is_none();

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(cancel_label).clicked() {
                    outcome = Some(false);
                }
                if ui
                    .add_enabled(valid, egui::Button::new(confirm_label))
                    .clicked()
                {
                    outcome = Some(true);
                }
            });
        });

        if outcome.is_none() && valid && ctx.input(|input| input.key_pressed(egui::Key::Enter)) {
            outcome = Some(true);
        }
        if outcome.is_none() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            outcome = Some(false);
        }

        match outcome {
            Some(false) => {}
            Some(true) => {
                let name = form.name.trim().to_string();
                match form.kind {
                    SaveSetFormKind::Create => actions.push(Action::CreateSaveSet(name)),
                    SaveSetFormKind::Clone => actions.push(Action::CloneSaveSet {
                        source: form.set_id.clone(),
                        name,
                    }),
                    SaveSetFormKind::Rename => actions.push(Action::RenameSaveSet {
                        id: form.set_id.clone(),
                        name,
                    }),
                }
                self.saveset_form = Some(form);
            }
            None => self.saveset_form = Some(form),
        }
    }

    pub(in crate::app) fn draw_conflicts_section(&mut self, ui: &mut egui::Ui) {
        let count = self.conflicts.len();
        let title = self.tf("conflicts.title", &[("count", count.to_string())]);
        let empty = self.t("conflicts.none");
        ui.collapsing(title, |ui| {
            if self.conflicts.is_empty() {
                ui.label(empty);
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt("lista-conflictos")
                .max_height(180.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for conflict in &self.conflicts {
                        let text = self.tf(
                            "deploy.conflict",
                            &[
                                ("path", conflict.path.clone()),
                                ("winner", conflict.winner.clone()),
                                ("losers", conflict.losers.join(", ")),
                            ],
                        );
                        ui.label(text);
                        if conflict.managed {
                            let text = self.t("deploy.conflict.managed");
                            ui.label(RichText::new(text).small().weak());
                        }
                        ui.separator();
                    }
                });
        });
    }
}

fn saveset_row(ui: &mut egui::Ui, set: &SaveSet, active: bool, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    let fill = if selected {
        ui.visuals().selection.bg_fill.linear_multiply(0.55)
    } else if response.hovered() {
        ui.visuals().faint_bg_color
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), fill);
    }
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(8.0, 6.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing.y = 2.0;
    row.horizontal(|ui| {
        let dot = if active {
            play_color()
        } else {
            ui.visuals().widgets.noninteractive.fg_stroke.color
        };
        ui.colored_label(dot, "●");
        let mut text = RichText::new(&set.name).size(14.0);
        if active {
            text = text.strong();
        }
        ui.add(egui::Label::new(text).truncate());
    });
    row.add(egui::Label::new(RichText::new(&set.id).small().weak()).truncate());
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
