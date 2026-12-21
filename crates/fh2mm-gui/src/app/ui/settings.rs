use crate::app::*;

impl App {
    pub(in crate::app) fn draw_settings(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let language_label = self.t("settings.language");
        let unreviewed_short = self.t("settings.language.unreviewed_short");
        let unreviewed = self.t("settings.language.unreviewed");
        let selected = self.translator.meta().name.clone();

        ui.heading(self.t("settings.title"));
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label(language_label);
            egui::ComboBox::from_id_salt("selector-idioma")
                .selected_text(selected)
                .width(260.0)
                .show_ui(ui, |ui| {
                    for meta in &self.languages {
                        let is_selected = meta.code == self.language;
                        let label = if meta.reviewed {
                            meta.name.clone()
                        } else {
                            format!("{} ({})", meta.name, unreviewed_short)
                        };
                        if ui.selectable_label(is_selected, label).clicked() && !is_selected {
                            actions.push(Action::SetLanguage(meta.code.clone()));
                        }
                    }
                });
        });
        if !self.translator.meta().reviewed {
            ui.label(RichText::new(unreviewed).weak());
        }

        ui.separator();
        let deploy_label = self.t("settings.launch.deploy_first");
        let mut deploy_first = self.deploy_before_launch;
        if ui.checkbox(&mut deploy_first, deploy_label).changed() {
            actions.push(Action::SetDeployBeforeLaunch(deploy_first));
        }

        ui.separator();
        let mut confirm_switch = self.confirm_save_set_switch;
        if ui
            .checkbox(&mut confirm_switch, self.t("settings.confirm_save_set"))
            .changed()
        {
            actions.push(Action::SetConfirmSaveSetSwitch(confirm_switch));
        }
        ui.label(RichText::new(self.t("settings.confirm_save_set.hint")).weak());

        ui.separator();
        let mut show_console = self.show_console;
        let console = ui.add_enabled(
            self.console_owned,
            egui::Checkbox::new(&mut show_console, self.t("settings.console")),
        );
        if console.changed() {
            actions.push(Action::SetShowConsole(show_console));
        }
        let console_hint = if self.console_owned {
            self.t("settings.console.hint")
        } else {
            self.t("settings.console.shared")
        };
        ui.label(RichText::new(console_hint).weak());

        ui.separator();
        ui.strong(self.t("settings.updates"));
        let mut check_updates = self.check_updates;
        if ui
            .checkbox(&mut check_updates, self.t("settings.updates.check_startup"))
            .changed()
        {
            actions.push(Action::SetCheckUpdates(check_updates));
        }
        let channel_label = self.t("settings.updates.channel");
        ui.horizontal(|ui| {
            ui.label(channel_label);
            egui::ComboBox::from_id_salt("selector-canal-actualizaciones")
                .selected_text(self.t(self.update_channel.i18n_key()))
                .width(180.0)
                .show_ui(ui, |ui| {
                    for channel in [Channel::Stable, Channel::Nightly] {
                        let selected = self.update_channel == channel;
                        if ui
                            .selectable_label(selected, self.t(channel.i18n_key()))
                            .clicked()
                            && !selected
                        {
                            actions.push(Action::SetUpdateChannel(channel));
                        }
                    }
                });
        });
        if self.update_channel == Channel::Nightly {
            ui.label(RichText::new(self.t("settings.updates.nightly_hint")).weak());
        }
        let checking = self.update_check.is_some();
        let check_label = if checking {
            self.t("settings.updates.checking")
        } else {
            self.t("settings.updates.check_now")
        };
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!checking, egui::Button::new(check_label))
                .clicked()
            {
                actions.push(Action::CheckUpdates);
            }
            if let Some(available) = &self.update_available
                && ui
                    .button(self.t("settings.updates.open_download"))
                    .clicked()
            {
                actions.push(Action::OpenReleaseUrl(available.release_url.clone()));
            }
        });
        let current = env!("CARGO_PKG_VERSION");
        ui.label(
            RichText::new(self.tf(
                "settings.updates.current",
                &[("version", current.to_string())],
            ))
            .weak(),
        );
        if let Some(available) = &self.update_available {
            let text = self.tf(
                "update.available.short",
                &[("version", available.version.clone())],
            );
            ui.label(RichText::new(text).strong());
        } else if let Some(note) = &self.update_note {
            ui.label(RichText::new(note.clone()).weak());
        }

        ui.separator();
        ui.strong(self.t("settings.game_info"));
        if let Some(instance) = &self.current {
            let name = self.tf(
                "common.name_id",
                &[("name", instance.name.clone()), ("id", instance.id.clone())],
            );
            ui.label(name);
            ui.label(
                RichText::new(self.tf(
                    "instance.game_dir",
                    &[("path", instance.game_dir.display().to_string())],
                ))
                .weak(),
            );
            if let Some(game) = &self.current_game {
                ui.label(
                    RichText::new(self.tf(
                        "instance.game",
                        &[("name", game.name.clone()), ("id", game.id.clone())],
                    ))
                    .weak(),
                );
            }
            let detected = game::detect_engine(&instance.game_dir);
            let engine = self.t(detected.i18n_key());
            ui.label(RichText::new(self.tf("instance.engine", &[("engine", engine)])).weak());
            if ui.button(self.t("instance.open_folder")).clicked() {
                actions.push(Action::OpenGameDir);
            }
        } else {
            ui.label(RichText::new(self.t("header.no_instance")).weak());
        }

        ui.separator();
        ui.strong(self.t("settings.data"));
        ui.label(RichText::new(self.t("settings.data.hint")).weak());
        let data_busy = self.job.is_some();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!data_busy, egui::Button::new(self.t("data.export.button")))
                .clicked()
            {
                actions.push(Action::BrowseDataExport);
            }
            if ui
                .add_enabled(!data_busy, egui::Button::new(self.t("data.import.zip")))
                .clicked()
            {
                actions.push(Action::BrowseDataImportZip);
            }
            if ui
                .add_enabled(!data_busy, egui::Button::new(self.t("data.import.folder")))
                .clicked()
            {
                actions.push(Action::BrowseDataImportDir);
            }
        });

        ui.add_space(4.0);
        ui.strong(self.t("settings.manage_instance"));
        let busy = self.job.is_some();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("instance.reload")))
                .clicked()
            {
                actions.push(Action::Reload);
            }
            if ui
                .add_enabled(!busy, egui::Button::new(self.t("instance.add")))
                .clicked()
            {
                actions.push(Action::ShowInstanceForm);
            }
            if ui
                .add_enabled(
                    !busy && self.current.is_some(),
                    egui::Button::new(self.t("instance.edit.button")),
                )
                .clicked()
            {
                actions.push(Action::ShowInstanceEdit);
            }
            if ui
                .add_enabled(
                    !busy && self.current.is_some(),
                    egui::Button::new(self.t("instance.delete")),
                )
                .clicked()
                && let Some(instance) = &self.current
            {
                actions.push(Action::RequestDeleteInstance(
                    instance.id.clone(),
                    instance.name.clone(),
                ));
            }
        });

        if self.instances.len() > 1 {
            ui.add_space(4.0);
            ui.label(RichText::new(self.t("instance.order.hint")).weak().small());
            let items: Vec<(String, String)> = self
                .instances
                .iter()
                .map(|item| {
                    let text = self.tf(
                        "common.name_id",
                        &[("name", item.name.clone()), ("id", item.id.clone())],
                    );
                    (item.id.clone(), text)
                })
                .collect();
            let count = items.len();
            for (index, (id, text)) in items.into_iter().enumerate() {
                ui.horizontal(|ui| {
                    if self.instance_id.as_deref() == Some(id.as_str()) {
                        ui.label(
                            RichText::new(self.t("profile.active_badge"))
                                .weak()
                                .size(12.0),
                        );
                    }
                    ui.label(text);
                    if ui
                        .add_enabled(
                            !busy && index > 0,
                            egui::Button::new(self.t("instance.order.up")),
                        )
                        .clicked()
                    {
                        actions.push(Action::MoveInstance {
                            id: id.clone(),
                            offset: -1,
                        });
                    }
                    if ui
                        .add_enabled(
                            !busy && index + 1 < count,
                            egui::Button::new(self.t("instance.order.down")),
                        )
                        .clicked()
                    {
                        actions.push(Action::MoveInstance { id, offset: 1 });
                    }
                });
            }
        }

        ui.separator();
        ui.strong(self.t("profile.title"));
        ui.add_space(4.0);
        self.draw_profile_controls(ui, actions);
    }
}
