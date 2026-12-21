use crate::app::theme::warn_color;
use crate::app::*;

impl App {
    pub(in crate::app) fn draw_instance_form(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        can_cancel: bool,
    ) {
        let title = self.t("instance.form.title");
        let hint_id = self.t("instance.form.hint_id");
        let name_label = self.t("common.name");
        let hint_name = self.t("instance.form.hint_name");
        let game_dir_label = self.t("instance.form.game_dir");
        let hint_dir = self.t("instance.form.hint_dir");
        let detect_label = self.t("instance.form.detect");
        let detect_engine_label = self.t("game.wizard.detect");
        let browse_label = self.t("common.browse");
        let create_label = self.t("instance.form.create");
        let cancel_label = self.t("common.cancel");
        let wizard_title = self.t("game.wizard.title");
        let game_name_label = self.t("game.wizard.game_name");
        let game_id_label = self.t("game.wizard.game_id");
        let game_id_hint = self.t("game.wizard.id_hint");
        let exe_label = self.t("game.wizard.exe");
        let exe_hint = self.t("game.wizard.exe_hint");
        let app_id_label = self.t("game.wizard.app_id");
        let app_id_hint = self.t("game.wizard.app_id_hint");
        let warning = self.t("game.wizard.warning");

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(title);
            ui.label(hint_id);
            egui::Grid::new("form-instancia")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(name_label);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_instance_name)
                            .hint_text(hint_name.clone())
                            .desired_width(420.0),
                    );
                    ui.end_row();

                    ui.label(game_dir_label);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_instance_dir)
                                .hint_text(hint_dir)
                                .desired_width(420.0),
                        );
                        if ui
                            .add_enabled(self.dialog.is_none(), egui::Button::new(browse_label))
                            .clicked()
                        {
                            actions.push(Action::BrowseGameDir);
                        }
                        if ui.button(detect_engine_label).clicked() {
                            actions.push(Action::DetectGameFolder);
                        }
                        if ui.button(detect_label).clicked() {
                            actions.push(Action::DetectSteam);
                        }
                    });
                    ui.end_row();
                });

            ui.separator();
            ui.strong(wizard_title);
            egui::Grid::new("form-juego")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(game_name_label);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_game_name)
                            .hint_text(hint_name)
                            .desired_width(420.0),
                    );
                    ui.end_row();

                    ui.label(game_id_label);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_game_id)
                            .hint_text(game_id_hint)
                            .desired_width(420.0),
                    );
                    ui.end_row();

                    ui.label(exe_label);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_game_exe)
                            .hint_text(exe_hint)
                            .desired_width(420.0),
                    );
                    ui.end_row();

                    ui.label(app_id_label);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_steam_app_id)
                                .hint_text(app_id_hint)
                                .desired_width(340.0),
                        );
                        if ui
                            .button(self.t("game.wizard.detect_steam"))
                            .on_hover_text(self.t("game.wizard.detect_steam_hint"))
                            .clicked()
                        {
                            actions.push(Action::DetectSteamGame);
                        }
                    });
                    ui.end_row();
                });

            if let Some(definition) = &self.draft_game {
                let engine = self.t(definition.engine.i18n_key());
                ui.label(self.tf("game.wizard.engine", &[("engine", engine)]));
                let root = if definition.content_root.trim().is_empty() {
                    ".".to_string()
                } else {
                    definition.content_root.clone()
                };
                ui.label(
                    RichText::new(self.tf(
                        "game.wizard.info",
                        &[("root", root), ("saves", definition.save_dir.clone())],
                    ))
                    .weak(),
                );
            }
            ui.colored_label(warn_color(), warning);

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.job.is_some(), egui::Button::new(create_label))
                    .clicked()
                {
                    actions.push(Action::CreateInstance);
                }
                if can_cancel && ui.button(cancel_label).clicked() {
                    actions.push(Action::CancelInstanceForm);
                }
            });
        });
    }

    pub(in crate::app) fn draw_instance_edit_form(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        let title = self.t("instance.edit.title");
        let name_label = self.t("common.name");
        let name = self
            .current
            .as_ref()
            .map(|i| i.name.clone())
            .unwrap_or_default();
        let game_dir_label = self.t("instance.form.game_dir");
        let browse_label = self.t("common.browse");
        let id_label = self.t("common.id");
        let id_hint = self.t("instance.edit.id_hint");
        let invalid_id = self.t("instance.edit.invalid_id");
        let valid_id = paths::validate_id(self.edit_instance_new_id.trim()).is_ok();
        let app_id_label = self.t("instance.edit.steam_app_id");
        let app_id_hint = self.t("instance.edit.steam_app_id_hint");
        let detect_label = self.t("game.wizard.detect_steam");
        let detect_hint = self.t("game.wizard.detect_steam_hint");
        let save_label = self.t("common.save");
        let cancel_label = self.t("common.cancel");
        let busy = self.job.is_some() || self.pending.is_some();

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(title);
            egui::Grid::new("form-editar-instancia")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(name_label);
                    ui.label(name);
                    ui.end_row();

                    ui.label(game_dir_label);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_instance_location)
                                .desired_width(420.0),
                        );
                        if ui
                            .add_enabled(self.dialog.is_none(), egui::Button::new(browse_label))
                            .clicked()
                        {
                            actions.push(Action::BrowseInstanceDir);
                        }
                    });
                    ui.end_row();

                    ui.label(id_label);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_instance_new_id)
                                .hint_text(id_hint)
                                .desired_width(260.0),
                        );
                        if !valid_id {
                            ui.colored_label(warn_color(), invalid_id);
                        }
                    });
                    ui.end_row();

                    ui.label(app_id_label);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_instance_steam_app_id)
                                .hint_text(app_id_hint)
                                .desired_width(260.0),
                        );
                        if ui.button(detect_label).on_hover_text(detect_hint).clicked() {
                            actions.push(Action::DetectEditSteam);
                        }
                    });
                    ui.end_row();
                });

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!busy && valid_id, egui::Button::new(save_label))
                    .clicked()
                {
                    actions.push(Action::SaveInstanceEdit);
                }
                if ui
                    .add_enabled(!busy, egui::Button::new(cancel_label))
                    .clicked()
                {
                    actions.push(Action::CancelInstanceEdit);
                }
            });
        });
    }

    pub(in crate::app) fn draw_profile_controls(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        let busy = self.job.is_some();
        let active_id = self
            .current
            .as_ref()
            .map(|instance| instance.active_profile.clone())
            .unwrap_or_default();
        let profiles = self.profiles.clone();
        let can_delete = !busy;

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("profile.new")))
                .clicked()
            {
                actions.push(Action::ShowProfileForm);
            }
        });
        let rename_label = self.t("profile.rename");
        let delete_label = self.t("profile.delete");
        for item in profiles {
            ui.horizontal(|ui| {
                let enabled = item.mods.iter().filter(|entry| entry.enabled).count();
                let text = self.tf(
                    "profile.selector_item",
                    &[
                        ("name", item.name.clone()),
                        ("enabled", enabled.to_string()),
                        ("total", item.mods.len().to_string()),
                    ],
                );
                ui.label(text);
                let is_active = item.id == active_id;
                if is_active {
                    ui.label(
                        RichText::new(self.t("profile.active_badge"))
                            .weak()
                            .size(12.0),
                    );
                }
                if ui
                    .add_enabled(!busy, egui::Button::new(&rename_label))
                    .clicked()
                {
                    actions.push(Action::ShowProfileRename(item.id.clone()));
                }
                if ui
                    .add_enabled(can_delete && !is_active, egui::Button::new(&delete_label))
                    .on_disabled_hover_text(self.t("profile.delete.active_hint"))
                    .clicked()
                {
                    actions.push(Action::RequestDeleteProfile(
                        item.id.clone(),
                        item.name.clone(),
                    ));
                }
            });
        }
        ui.label(
            RichText::new(self.t("profile.active_hint"))
                .weak()
                .size(12.0),
        );

        if let Some(status) = &self.status {
            if status.pending {
                ui.colored_label(warn_color(), self.t("profile.pending"));
            }
            for warning in &status.warnings {
                let text = self.tf(warning.i18n_key(), &warning.i18n_args());
                ui.colored_label(warn_color(), text);
            }
        }
    }

    pub(in crate::app) fn draw_profile_form(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        let title = self.t("profile.form.title");
        let id_label = self.t("common.id");
        let id_hint = self.t("profile.form.id_hint");
        let name_label = self.t("common.name");
        let hint_name = self.t("profile.form.hint_name");
        let create_label = self.t("profile.form.create");
        let cancel_label = self.t("common.cancel");
        let derived = paths::slugify(self.new_profile_name.trim());

        let follow = self
            .current
            .as_ref()
            .map(|instance| instance.profile_switch_saves == ProfileSwitchSaves::FollowProfile)
            .unwrap_or(false);
        let has_active = self
            .current
            .as_ref()
            .and_then(|instance| instance.active_save_set.as_ref())
            .is_some();
        let has_sets = !self.save_sets.is_empty();
        let saves_title = self.t("profile.form.saves_title");
        let saves_hint = self.t("profile.form.saves_hint");
        let keep_label = self.t("profile.form.saves_keep");
        let new_label = self.t("profile.form.saves_new");
        let clone_label = self.t("profile.form.saves_clone");
        let existing_label = self.t("profile.form.saves_existing");
        let saves_name_hint = self.t("profile.form.saves_name_hint");
        let saves_note = self.t("profile.form.saves_note");
        let keep_note = self.t("profile.form.saves_note_keep");
        let no_active_hint = self.t("profile.form.saves_no_active");
        let no_sets_hint = self.t("saveset.empty");
        let none_selected = self.t("saveset.none_selected");
        let typed_set_name = self.new_profile_saveset_name.trim().to_string();
        let effective_set_name = if typed_set_name.is_empty() {
            self.new_profile_name.trim().to_string()
        } else {
            typed_set_name
        };
        let derived_set = paths::slugify(&effective_set_name);
        let set_items: Vec<(String, String)> = self
            .save_sets
            .iter()
            .map(|set| {
                let text = self.tf(
                    "common.name_id",
                    &[("name", set.name.clone()), ("id", set.id.clone())],
                );
                (set.id.clone(), text)
            })
            .collect();
        let selected_set = set_items
            .iter()
            .find(|(id, _)| id == &self.new_profile_saveset_existing)
            .map(|(_, text)| text.clone())
            .unwrap_or(none_selected);

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(title);
            egui::Grid::new("form-perfil")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(name_label.as_str());
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_profile_name)
                            .hint_text(hint_name)
                            .desired_width(280.0),
                    );
                    ui.end_row();

                    ui.label(id_label.as_str());
                    match &derived {
                        Some(id) => ui.label(RichText::new(id.as_str()).monospace()),
                        None => ui.label(RichText::new("—").weak()),
                    };
                    ui.end_row();
                });
            ui.label(RichText::new(id_hint).small().weak());

            if follow {
                ui.separator();
                ui.strong(saves_title);
                ui.label(RichText::new(saves_hint).small().weak());
                ui.radio_value(
                    &mut self.new_profile_saveset,
                    ProfileSaveSetChoice::Keep,
                    keep_label,
                );
                ui.radio_value(
                    &mut self.new_profile_saveset,
                    ProfileSaveSetChoice::New,
                    new_label,
                );
                ui.add_enabled_ui(has_active, |ui| {
                    ui.radio_value(
                        &mut self.new_profile_saveset,
                        ProfileSaveSetChoice::CloneActive,
                        clone_label,
                    )
                    .on_disabled_hover_text(no_active_hint);
                });
                ui.add_enabled_ui(has_sets, |ui| {
                    ui.radio_value(
                        &mut self.new_profile_saveset,
                        ProfileSaveSetChoice::Existing,
                        existing_label,
                    )
                    .on_disabled_hover_text(no_sets_hint);
                });

                match self.new_profile_saveset {
                    ProfileSaveSetChoice::New | ProfileSaveSetChoice::CloneActive => {
                        ui.horizontal(|ui| {
                            ui.label(name_label.as_str());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_profile_saveset_name)
                                    .hint_text(saves_name_hint)
                                    .desired_width(280.0),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(id_label.as_str());
                            match &derived_set {
                                Some(id) => ui.label(RichText::new(id.as_str()).monospace()),
                                None => ui.label(RichText::new("—").weak()),
                            };
                        });
                    }
                    ProfileSaveSetChoice::Existing => {
                        egui::ComboBox::from_id_salt("profile-saveset-selector")
                            .selected_text(selected_set)
                            .width(320.0)
                            .show_ui(ui, |ui| {
                                for (id, text) in &set_items {
                                    if ui
                                        .selectable_label(
                                            id == &self.new_profile_saveset_existing,
                                            text,
                                        )
                                        .clicked()
                                    {
                                        self.new_profile_saveset_existing = id.clone();
                                    }
                                }
                            });
                    }
                    ProfileSaveSetChoice::Keep => {}
                }
                ui.label(RichText::new(saves_note).small().weak());
            } else {
                ui.label(RichText::new(keep_note).small().weak());
            }

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.job.is_some() && derived.is_some(),
                        egui::Button::new(create_label),
                    )
                    .clicked()
                {
                    actions.push(Action::CreateProfile);
                }
                if ui.button(cancel_label).clicked() {
                    actions.push(Action::CancelProfileForm);
                }
            });
        });
    }

    pub(in crate::app) fn draw_profile_rename_form(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
    ) {
        let title = self.t("profile.rename.title");
        let name_label = self.t("common.name");
        let hint_name = self.t("profile.form.hint_name");
        let save_label = self.t("profile.rename.save");
        let cancel_label = self.t("common.cancel");
        let id_line = self.tf(
            "profile.rename.id",
            &[("id", self.rename_profile_id.clone())],
        );

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(title);
            egui::Grid::new("form-perfil-renombrar")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(name_label);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.rename_profile_name)
                            .hint_text(hint_name)
                            .desired_width(280.0),
                    );
                    ui.end_row();
                });
            ui.label(RichText::new(id_line).small().weak());
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.job.is_none() && !self.rename_profile_name.trim().is_empty(),
                        egui::Button::new(save_label),
                    )
                    .clicked()
                {
                    actions.push(Action::RenameProfile);
                }
                if ui.button(cancel_label).clicked() {
                    actions.push(Action::CancelProfileRename);
                }
            });
        });
    }
}
