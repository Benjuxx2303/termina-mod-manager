use crate::app::labels::files_label;
use crate::app::theme::{error_color, neutral_color, ok_color, play_color, warn_color};
use crate::app::widgets::status_pill;
use crate::app::*;

impl App {
    pub(in crate::app) fn draw_header(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let busy = self.job.is_some();
        let has_instance = self.current.is_some();
        let has_app_id = self
            .current
            .as_ref()
            .zip(self.current_game.as_ref())
            .is_some_and(|(instance, definition)| {
                instance.effective_steam_app_id(definition).is_some()
            });
        let instance_text = self
            .current
            .as_ref()
            .map(|item| item.name.clone())
            .unwrap_or_else(|| self.t("header.no_instance"));

        ui.add_space(4.0);
        let mut right_actions = Vec::new();
        egui::Sides::new().height(32.0).show(
            ui,
            |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    egui::ComboBox::from_id_salt("selector-instancia")
                        .selected_text(RichText::new(instance_text).size(15.0).strong())
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for item in &self.instances {
                                let selected =
                                    self.instance_id.as_deref() == Some(item.id.as_str());
                                let text = self.tf(
                                    "common.name_id",
                                    &[("name", item.name.clone()), ("id", item.id.clone())],
                                );
                                if ui.selectable_label(selected, text).clicked() && !selected {
                                    actions.push(Action::SelectInstance(item.id.clone()));
                                }
                            }
                        });
                });
                if ui
                    .add_enabled(!busy, egui::Button::new("＋"))
                    .on_hover_text(self.t("instance.add"))
                    .clicked()
                {
                    actions.push(Action::ShowInstanceForm);
                }

                if !self.profiles.is_empty() {
                    ui.add_space(10.0);
                    let selected_profile = self.profile_display_name();
                    let active_id = self
                        .current
                        .as_ref()
                        .map(|item| item.active_profile.clone())
                        .unwrap_or_default();
                    ui.add_enabled_ui(!busy, |ui| {
                        egui::ComboBox::from_id_salt("selector-perfil")
                            .selected_text(selected_profile)
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for item in &self.profiles {
                                    let enabled =
                                        item.mods.iter().filter(|entry| entry.enabled).count();
                                    let text = self.tf(
                                        "profile.selector_item",
                                        &[
                                            ("name", item.name.clone()),
                                            ("enabled", enabled.to_string()),
                                            ("total", item.mods.len().to_string()),
                                        ],
                                    );
                                    let mut select = false;
                                    let mut delete = false;
                                    egui::Sides::new().show(
                                        ui,
                                        |ui| {
                                            if ui
                                                .selectable_label(item.id == self.profile_id, text)
                                                .clicked()
                                                && item.id != self.profile_id
                                            {
                                                select = true;
                                            }
                                        },
                                        |ui| {
                                            let can_delete = item.id != active_id;
                                            if ui
                                                .add_enabled(
                                                    can_delete,
                                                    egui::Button::new("✕").small(),
                                                )
                                                .on_hover_text(self.t("profile.delete"))
                                                .on_disabled_hover_text(
                                                    self.t("profile.delete.active_hint"),
                                                )
                                                .clicked()
                                            {
                                                ui.close();
                                                delete = true;
                                            }
                                        },
                                    );
                                    if select {
                                        actions.push(Action::SelectProfile(item.id.clone()));
                                    } else if delete {
                                        actions.push(Action::RequestDeleteProfile(
                                            item.id.clone(),
                                            item.name.clone(),
                                        ));
                                    }
                                }
                            });
                    });
                    if self.dirty
                        && ui
                            .label(RichText::new("●").color(warn_color()))
                            .on_hover_text(self.t("profile.snapshot.dirty"))
                            .clicked()
                    {
                        actions.push(Action::SetPage(Page::Copies));
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("＋"))
                        .on_hover_text(self.t("profile.new"))
                        .clicked()
                    {
                        actions.push(Action::ShowProfileForm);
                    }
                    let selected = self
                        .profiles
                        .iter()
                        .find(|item| item.id == self.profile_id)
                        .map(|item| (item.id.clone(), item.name.clone()));
                    if let Some((id, name)) = selected {
                        let active_id = self
                            .current
                            .as_ref()
                            .map(|instance| instance.active_profile.clone())
                            .unwrap_or_default();
                        let can_delete = !busy && id != active_id;
                        let menu = ui.menu_button(RichText::new("⋯"), |ui| {
                            if ui
                                .add_enabled(!busy, egui::Button::new(self.t("profile.rename")))
                                .clicked()
                            {
                                ui.close();
                                actions.push(Action::ShowProfileRename(id.clone()));
                            }
                            if ui
                                .add_enabled(
                                    can_delete,
                                    egui::Button::new(self.t("profile.delete")),
                                )
                                .on_disabled_hover_text(self.t("profile.delete.active_hint"))
                                .clicked()
                            {
                                ui.close();
                                actions
                                    .push(Action::RequestDeleteProfile(id.clone(), name.clone()));
                            }
                        });
                        menu.response.on_hover_text(self.t("profile.more"));
                    }
                }
            },
            |ui| {
                let play_label = if has_app_id {
                    self.t("deploy.launch")
                } else {
                    self.t("launch.exe")
                };
                let direct_launch = cfg!(windows);
                let steam_only = !has_app_id && !direct_launch;
                let play = egui::Button::new(
                    RichText::new(format!("▶ {play_label}"))
                        .size(16.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(play_color())
                .corner_radius(8);
                let play = ui.add_enabled(!busy && has_instance && !steam_only, play);
                let play = if steam_only {
                    play.on_disabled_hover_text(self.t("launch.requires_steam"))
                } else {
                    play
                };
                if play.clicked() {
                    right_actions.push(Action::Start(Box::new(JobInput {
                        job: if has_app_id {
                            Job::LaunchSteam
                        } else {
                            Job::LaunchExe
                        },
                        import_path: None,
                        profile_id: None,
                    })));
                }
                if has_app_id || direct_launch {
                    let launch_menu = ui.menu_button(RichText::new("▾").size(14.0), |ui| {
                        if has_app_id
                            && ui
                                .add_enabled(!busy, egui::Button::new(self.t("launch.steam")))
                                .clicked()
                        {
                            ui.close();
                            right_actions.push(Action::Start(Box::new(JobInput {
                                job: Job::LaunchSteam,
                                import_path: None,
                                profile_id: None,
                            })));
                        }
                        if direct_launch
                            && ui
                                .add_enabled(
                                    !busy,
                                    egui::Button::new(self.t("header.launch_direct")),
                                )
                                .clicked()
                        {
                            ui.close();
                            right_actions.push(Action::Start(Box::new(JobInput {
                                job: Job::LaunchExe,
                                import_path: None,
                                profile_id: None,
                            })));
                        }
                    });
                    launch_menu
                        .response
                        .on_hover_text(self.t("header.play_menu"));
                }

                let pending = self.status.as_ref().is_some_and(|status| status.pending);
                let more = ui.menu_button("⋯", |ui| {
                    if ui
                        .add_enabled(
                            !busy && has_instance,
                            egui::Button::new(self.t("deploy.button")),
                        )
                        .clicked()
                    {
                        ui.close();
                        right_actions.push(Action::Start(Box::new(JobInput {
                            job: Job::Deploy,
                            import_path: None,
                            profile_id: None,
                        })));
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new(self.t("deploy.restore_button")))
                        .clicked()
                    {
                        ui.close();
                        right_actions.push(Action::RequestRestore);
                    }
                    if ui
                        .add_enabled(
                            !busy && pending,
                            egui::Button::new(self.t("deploy.repair_button")),
                        )
                        .clicked()
                    {
                        ui.close();
                        right_actions.push(Action::Start(Box::new(JobInput {
                            job: Job::Repair,
                            import_path: None,
                            profile_id: None,
                        })));
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            has_instance,
                            egui::Button::new(self.t("instance.open_folder")),
                        )
                        .clicked()
                    {
                        ui.close();
                        right_actions.push(Action::OpenGameDir);
                    }
                    if ui.button(self.t("instance.reload")).clicked() {
                        ui.close();
                        right_actions.push(Action::Reload);
                    }
                    if ui.button(self.t("instance.add")).clicked() {
                        ui.close();
                        right_actions.push(Action::ShowInstanceForm);
                    }
                    if ui
                        .add_enabled(
                            !busy && has_instance,
                            egui::Button::new(self.t("instance.delete")),
                        )
                        .clicked()
                        && let Some(instance) = &self.current
                    {
                        ui.close();
                        right_actions.push(Action::RequestDeleteInstance(
                            instance.id.clone(),
                            instance.name.clone(),
                        ));
                    }
                });
                more.response.on_hover_text(self.t("header.more"));
            },
        );
        actions.extend(right_actions);

        ui.horizontal(|ui| {
            if let Some(game) = &self.current_game {
                let line = self.tf(
                    "instance.game",
                    &[("name", game.name.clone()), ("id", game.id.clone())],
                );
                let label = ui.label(RichText::new(line).weak().size(12.0));
                if let Some(instance) = &self.current {
                    label.on_hover_text(self.tf(
                        "instance.game_dir",
                        &[("path", instance.game_dir.display().to_string())],
                    ));
                }
            }
            ui.add_space(12.0);
            self.draw_status(ui);
            if let Some(available) = self.update_available.clone() {
                let label = self.tf(
                    "update.available.button",
                    &[("version", available.version.clone())],
                );
                if ui.button(RichText::new(label).color(ok_color())).clicked() {
                    actions.push(Action::OpenReleaseUrl(available.release_url));
                }
            }
        });
        ui.add_space(4.0);
    }

    pub(in crate::app) fn draw_status(&self, ui: &mut egui::Ui) {
        let active_profile = self
            .current
            .as_ref()
            .map(|instance| instance.active_profile.as_str())
            .unwrap_or_default();
        let conflict_tooltip = self.tf(
            "conflicts.title",
            &[("count", self.conflicts.len().to_string())],
        );
        let (dot, text, tooltip) = if let Some(job) = &self.job {
            (
                warn_color(),
                self.t("header.status.busy"),
                job.label.clone(),
            )
        } else if self.status.as_ref().is_some_and(|status| status.pending) {
            (
                warn_color(),
                self.t("header.status.pending"),
                self.t("profile.pending"),
            )
        } else if let Some(deployed) = self
            .status
            .as_ref()
            .and_then(|status| status.deployed.as_ref())
        {
            let detail = self.tf(
                "profile.deployed",
                &[
                    ("profile", deployed.profile.clone()),
                    ("files", files_label(&self.translator, deployed.entries)),
                    ("date", deployed.deployed_at.clone()),
                ],
            );
            if deployed.profile != active_profile {
                (warn_color(), self.t("header.status.other_profile"), detail)
            } else if self.conflicts.is_empty() {
                (ok_color(), self.t("header.status.deployed"), detail)
            } else {
                (
                    warn_color(),
                    self.tf(
                        "header.status.conflicts",
                        &[("count", self.conflicts.len().to_string())],
                    ),
                    conflict_tooltip,
                )
            }
        } else if self.conflicts.is_empty() {
            (
                neutral_color(),
                self.t("header.status.not_deployed"),
                self.t("profile.not_deployed"),
            )
        } else {
            (
                warn_color(),
                self.tf(
                    "header.status.conflicts",
                    &[("count", self.conflicts.len().to_string())],
                ),
                conflict_tooltip,
            )
        };
        status_pill(ui, dot, &text, &tooltip);
    }

    pub(in crate::app) fn draw_sidebar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        ui.add_space(6.0);
        ui.label(RichText::new(self.t("app.title")).size(18.0).strong());
        ui.add_space(8.0);

        let entries = [
            (Page::Mods, self.t("nav.mods")),
            (Page::Saves, self.t("nav.saves")),
            (Page::Copies, self.t("nav.copies")),
            (Page::Settings, self.t("nav.settings")),
        ];
        for (page, label) in entries {
            let selected = self.page == page;
            let text = RichText::new(label).size(15.0);
            if ui
                .add_sized(
                    [ui.available_width(), 30.0],
                    egui::Button::new(text).selected(selected).frame(selected),
                )
                .clicked()
                && !selected
            {
                actions.push(Action::SetPage(page));
            }
        }

        ui.add_space(12.0);
        ui.separator();
        let log_label = self.t("nav.log");
        if ui
            .add_sized(
                [ui.available_width(), 28.0],
                egui::Button::new(log_label).frame(false),
            )
            .on_hover_text(self.t("nav.log_toggle"))
            .clicked()
        {
            actions.push(Action::ToggleLog);
        }
        if !self.conflicts.is_empty() {
            let text = self.tf(
                "nav.conflicts",
                &[("count", self.conflicts.len().to_string())],
            );
            if ui
                .add_sized(
                    [ui.available_width(), 28.0],
                    egui::Button::new(RichText::new(text).color(warn_color())).frame(false),
                )
                .clicked()
            {
                actions.push(Action::SetPage(Page::Mods));
            }
        }
        if self.error.is_some() {
            ui.colored_label(error_color(), format!("● {}", self.t("common.error")));
        }
    }
}
