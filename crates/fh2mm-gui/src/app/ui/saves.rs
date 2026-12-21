use fh2mm_core::saveset::SaveSet;

use crate::app::labels::switch_mode_label;
use crate::app::savesets::derive_saveset_form;
use crate::app::theme::{play_color, warn_color};
use crate::app::widgets::{action_button, mod_cell, status_pill};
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
                self.draw_saveset_usage(ui, &set);
                ui.separator();
                self.draw_saveset_backups(ui, actions, busy);
                ui.separator();
                self.draw_saveset_profile(ui, actions, busy, &set);
                ui.separator();
                self.draw_saveset_maintenance(ui, actions, busy, &set, is_active, active.is_some());
            });
    }

    fn draw_saveset_usage(&mut self, ui: &mut egui::Ui, set: &SaveSet) {
        ui.strong(self.t("saveset.usage.heading"));
        let Some(instance) = self.current.as_ref() else {
            return;
        };
        let Ok(used) = saveset::usage(&self.data_root, &instance.id, &set.id) else {
            return;
        };
        ui.horizontal(|ui| {
            let text = self.tf(
                "saveset.usage.instance",
                &[
                    ("name", used.instance_name.clone()),
                    ("id", used.instance_id.clone()),
                ],
            );
            ui.label(text);
            if used.active_in_game {
                let tooltip = self.t("saveset.usage.active");
                status_pill(ui, play_color(), &self.t("saveset.active_badge"), &tooltip);
            }
        });
        if used.profiles.is_empty() {
            ui.label(
                RichText::new(self.t("saveset.usage.no_profiles"))
                    .small()
                    .weak(),
            );
            return;
        }
        let names: Vec<String> = used
            .profiles
            .iter()
            .map(|profile| format!("{} ({})", profile.name, profile.id))
            .collect();
        ui.label(self.tf("saveset.usage.profiles", &[("profiles", names.join(", "))]));
        if !used.follow_profile_mode {
            ui.label(
                RichText::new(self.t("saveset.usage.keep_mode_hint"))
                    .small()
                    .weak(),
            );
        }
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

            let search_hint = self.t("conflicts.search.hint");
            let search_label = self.t("conflicts.search");
            let clear_tooltip = self.t("conflicts.search.clear");
            ui.horizontal(|ui| {
                ui.label(search_label);
                ui.add(
                    egui::TextEdit::singleline(&mut self.conflict_search)
                        .hint_text(search_hint)
                        .desired_width(260.0),
                );
                if !self.conflict_search.is_empty()
                    && ui.button("✕").on_hover_text(clear_tooltip).clicked()
                {
                    self.conflict_search.clear();
                }
            });

            // Conflicts won and lost by each mod, sorted by visible name.
            let mut stats: Vec<(String, String, usize, usize)> = Vec::new();
            for conflict in &self.conflicts {
                let entries = std::iter::once((conflict.winner.as_str(), true))
                    .chain(conflict.losers.iter().map(|loser| (loser.as_str(), false)));
                for (id, won) in entries {
                    let position = match stats.iter().position(|item| item.0 == id) {
                        Some(position) => position,
                        None => {
                            let name = self.mod_display_name(id);
                            stats.push((id.to_string(), name, 0, 0));
                            stats.len() - 1
                        }
                    };
                    if won {
                        stats[position].2 += 1;
                    } else {
                        stats[position].3 += 1;
                    }
                }
            }
            stats.sort_by(|a, b| {
                a.1.to_lowercase()
                    .cmp(&b.1.to_lowercase())
                    .then_with(|| a.0.cmp(&b.0))
            });

            let by_mod_label = self.t("conflicts.by_mod");
            let wins_label = self.t("conflicts.mod_tooltip.wins");
            let losses_label = self.t("conflicts.mod_tooltip.losses");
            let mut filter_toggle: Option<Option<String>> = None;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(by_mod_label).small().weak());
                for (id, name, wins, losses) in &stats {
                    let selected = self.conflict_filter.as_deref() == Some(id.as_str());
                    let label = self.tf(
                        "conflicts.by_mod.item",
                        &[
                            ("mod", name.clone()),
                            ("wins", wins.to_string()),
                            ("losses", losses.to_string()),
                        ],
                    );
                    let tooltip = format!("{wins_label}: {wins} · {losses_label}: {losses}");
                    if ui
                        .selectable_label(selected, label)
                        .on_hover_text(tooltip)
                        .clicked()
                    {
                        filter_toggle = Some(if selected { None } else { Some(id.clone()) });
                    }
                }
            });
            if let Some(next) = filter_toggle {
                self.conflict_filter = next;
            }

            let query = self.conflict_search.trim().to_lowercase();
            let active_filter = self.conflict_filter.clone();
            let rows: Vec<(String, String, String, bool, String)> = self
                .conflicts
                .iter()
                .filter_map(|conflict| {
                    if let Some(active) = &active_filter
                        && conflict.winner != *active
                        && !conflict.losers.contains(active)
                    {
                        return None;
                    }
                    let winner = self.mod_display_name(&conflict.winner);
                    let losers_text = conflict
                        .losers
                        .iter()
                        .map(|id| self.mod_display_name(id))
                        .collect::<Vec<_>>()
                        .join(", ");
                    if !query.is_empty()
                        && !conflict.path.to_lowercase().contains(&query)
                        && !winner.to_lowercase().contains(&query)
                        && !losers_text.to_lowercase().contains(&query)
                    {
                        return None;
                    }
                    let full = self.tf(
                        "deploy.conflict",
                        &[
                            ("path", conflict.path.clone()),
                            ("winner", winner.clone()),
                            ("losers", losers_text.clone()),
                        ],
                    );
                    Some((
                        conflict.path.clone(),
                        winner,
                        losers_text,
                        conflict.managed,
                        full,
                    ))
                })
                .collect();

            if rows.is_empty() {
                ui.label(RichText::new(self.t("conflicts.none_filtered")).weak());
                return;
            }

            // Table columns: path takes the remaining width.
            const WIN_W: f32 = 190.0;
            const LOSE_W: f32 = 220.0;
            const MANAGED_W: f32 = 92.0;
            const GAP: f32 = 6.0;
            const MARGIN: f32 = 10.0;
            let fixed = 2.0 * MARGIN + WIN_W + LOSE_W + MANAGED_W + 3.0 * GAP;
            let path_w = (ui.available_width() - fixed - 12.0).max(160.0);

            let path_header = self.t("conflicts.col.path");
            let winner_header = self.t("conflicts.col.winner");
            let losers_header = self.t("conflicts.col.losers");
            let managed_header = self.t("conflicts.col.managed");
            let managed_tag = self.t("conflicts.col.managed_tag");
            let managed_tooltip = self.t("deploy.conflict.managed");
            let header = |ui: &mut egui::Ui, text: String, width: f32| {
                mod_cell(ui, width, |ui| {
                    ui.label(RichText::new(text).small().weak());
                });
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(MARGIN);
                header(ui, path_header, path_w);
                ui.add_space(GAP);
                header(ui, winner_header, WIN_W);
                ui.add_space(GAP);
                header(ui, losers_header, LOSE_W);
                ui.add_space(GAP);
                header(ui, managed_header, MANAGED_W);
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("lista-conflictos")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (path, winner, losers, managed, full) in &rows {
                        let frame = egui::Frame::NONE
                            .fill(ui.visuals().panel_fill)
                            .inner_margin(egui::Margin::symmetric(10, 4));
                        frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.add_space(MARGIN);
                                mod_cell(ui, path_w, |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(path).size(13.5)).truncate(),
                                    )
                                    .on_hover_text(full);
                                });
                                ui.add_space(GAP);
                                mod_cell(ui, WIN_W, |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(winner).size(13.5))
                                            .truncate(),
                                    )
                                    .on_hover_text(full);
                                });
                                ui.add_space(GAP);
                                mod_cell(ui, LOSE_W, |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(losers).size(13.5).weak())
                                            .truncate(),
                                    )
                                    .on_hover_text(full);
                                });
                                ui.add_space(GAP);
                                mod_cell(ui, MANAGED_W, |ui| {
                                    if *managed {
                                        ui.label(RichText::new(managed_tag.clone()).small().weak())
                                            .on_hover_text(managed_tooltip.clone());
                                    }
                                });
                            });
                        });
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
