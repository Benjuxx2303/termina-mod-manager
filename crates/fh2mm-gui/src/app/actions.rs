use super::labels::switch_mode_label;
use super::*;

// Dispatch of the actions collected while drawing.

impl Action {
    /// Actions that touch the instance, profile, save-set or library state on
    /// disk. They must not run while a background job is writing the same data.
    fn mutates_state(&self) -> bool {
        matches!(
            self,
            Self::SelectInstance(_)
                | Self::ToggleMod { .. }
                | Self::MoveMod { .. }
                | Self::RemoveMod(_)
                | Self::DeleteMod(_)
                | Self::AddMod(_)
                | Self::CreateInstance
                | Self::DeleteInstance(_)
                | Self::CreateProfile
                | Self::RenameProfile
                | Self::DeleteProfile(_)
                | Self::ClearProfileSaveSet
                | Self::BackupSaveSet
                | Self::RestoreBackup(_)
                | Self::AdoptSaves
                | Self::ActivateSaveSet(_)
                | Self::CreateSaveSet(_)
                | Self::CloneSaveSet { .. }
                | Self::RenameSaveSet { .. }
                | Self::ConfirmDeleteSaveSet(_)
                | Self::ConfirmDetachSaves
                | Self::SetSwitchMode(_)
                | Self::RequestLinkProfileSaveSet(_)
                | Self::LinkProfileSaveSet(_)
                | Self::SaveSnapshot
                | Self::ApplyLoadSnapshot(_)
                | Self::ApplyRestoreProfile
                | Self::ApplyLoadFile(_)
                | Self::ApplyInstanceEdit { .. }
                | Self::MoveInstance { .. }
                | Self::RunDataImport { .. }
        )
    }
}

impl App {
    pub(in crate::app) fn apply(&mut self, action: Action) {
        if action.mutates_state() && self.job.is_some() {
            let message = self.t("activity.busy");
            self.fail(message);
            return;
        }
        match action {
            Action::Reload => self.reload(),
            Action::ClearLogs => self.logs.clear(),
            Action::ClearError => self.error = None,
            Action::SetLanguage(code) => self.set_language(code),
            Action::SetDeployBeforeLaunch(enabled) => {
                match config::set_deploy_before_launch(&self.data_root, enabled) {
                    Ok(()) => self.deploy_before_launch = enabled,
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::SetConfirmSaveSetSwitch(enabled) => {
                match config::set_confirm_save_set_switch(&self.data_root, enabled) {
                    Ok(()) => self.confirm_save_set_switch = enabled,
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::RequestRestore => self.request_restore(),
            Action::SetPage(page) => self.page = page,
            Action::ToggleLog => self.show_log = !self.show_log,
            Action::SetShowConsole(show) => self.set_show_console(show),
            Action::CheckUpdates => self.start_update_check(true),
            Action::SetCheckUpdates(enabled) => {
                if let Err(err) = config::set_check_updates(&self.data_root, enabled) {
                    let message = self.error_text(&err);
                    self.fail(message);
                } else {
                    self.check_updates = enabled;
                    if enabled && self.update_check.is_none() {
                        self.start_update_check(false);
                    }
                }
            }
            Action::SetUpdateChannel(channel) => {
                if let Err(err) = config::set_update_channel(&self.data_root, channel) {
                    let message = self.error_text(&err);
                    self.fail(message);
                } else {
                    self.update_channel = channel;
                    self.update_available = None;
                    self.update_note = None;
                    self.update_check = None;
                    self.start_update_check(false);
                }
            }
            Action::OpenReleaseUrl(url) => {
                if let Err(err) = update::open_release_page(&url) {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
            }
            Action::BrowseDataExport => self.open_data_export_dialog(),
            Action::BrowseDataImportZip => self.open_data_import_zip_dialog(),
            Action::BrowseDataImportDir => self.open_data_import_dir_dialog(),
            Action::RunDataImport { source, categories } => {
                self.run_data_import(source, categories)
            }
            Action::Start(input) => self.start_job(*input),
            action @ (Action::ToggleMod { .. }
            | Action::MoveMod { .. }
            | Action::RequestRemoveMod { .. }
            | Action::RemoveMod(..)
            | Action::RequestDeleteMod { .. }
            | Action::DeleteMod(..)
            | Action::OpenMod(..)
            | Action::ExportMod(..)
            | Action::AddMod(..)
            | Action::BrowseModFiles) => self.apply_mod_action(action),
            action @ (Action::SelectInstance(..)
            | Action::CreateInstance
            | Action::RequestDeleteInstance(..)
            | Action::DeleteInstance(..)
            | Action::DetectSteam
            | Action::DetectSteamGame
            | Action::DetectGameFolder
            | Action::CancelInstanceForm
            | Action::ShowInstanceForm
            | Action::BrowseGameDir
            | Action::OpenGameDir
            | Action::ShowInstanceEdit
            | Action::CancelInstanceEdit
            | Action::SaveInstanceEdit
            | Action::BrowseInstanceDir
            | Action::ApplyInstanceEdit { .. }
            | Action::MoveInstance { .. }
            | Action::DetectEditSteam) => self.apply_instance_action(action),
            action @ (Action::SelectProfile(..)
            | Action::CreateProfile
            | Action::ShowProfileRename(..)
            | Action::RenameProfile
            | Action::CancelProfileRename
            | Action::RequestDeleteProfile(..)
            | Action::DeleteProfile(..)
            | Action::CancelProfileForm
            | Action::SaveSnapshot
            | Action::SelectSnapshot(..)
            | Action::RequestLoadSnapshot
            | Action::RequestRestoreProfile
            | Action::ApplyLoadSnapshot(..)
            | Action::ApplyRestoreProfile
            | Action::ApplyLoadFile(..)
            | Action::BrowseProfileLoad
            | Action::BrowseProfileExport
            | Action::BrowseProfileImport
            | Action::ShowProfileForm
            | Action::ClearProfileSaveSet) => self.apply_profile_action(action),
            action @ (Action::SelectSaveSet(..)
            | Action::BackupSaveSet
            | Action::RequestRestoreBackup(..)
            | Action::RestoreBackup(..)
            | Action::RequestFollowProfile
            | Action::AdoptSaves
            | Action::ActivateSaveSet(..)
            | Action::ShowSaveSetForm(..)
            | Action::CreateSaveSet(..)
            | Action::CloneSaveSet { .. }
            | Action::RenameSaveSet { .. }
            | Action::RequestDeleteSaveSet(..)
            | Action::ConfirmDeleteSaveSet(..)
            | Action::RequestDetachSaves
            | Action::ConfirmDetachSaves
            | Action::ExportSaveSet
            | Action::BrowseSaveSetImport
            | Action::OpenSaveSet(..)
            | Action::SetSwitchMode(..)
            | Action::RequestLinkProfileSaveSet(..)
            | Action::LinkProfileSaveSet(..)) => self.apply_saveset_action(action),
        }
    }

    fn apply_mod_action(&mut self, action: Action) {
        match action {
            Action::ToggleMod { id, enabled } => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match profile::set_enabled(
                    &self.data_root,
                    &instance_id,
                    &self.profile_id,
                    &id,
                    enabled,
                ) {
                    Ok(_) => {
                        let key = if enabled {
                            "profile.mod.toggle_on"
                        } else {
                            "profile.mod.toggle_off"
                        };
                        let message = self.tf(key, &[("id", id)]);
                        self.log(Level::Ok, message);
                        self.reload_profile();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::MoveMod { id, position } => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match profile::move_mod(
                    &self.data_root,
                    &instance_id,
                    &self.profile_id,
                    &id,
                    position,
                ) {
                    Ok(_) => self.reload_profile(),
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::RequestRemoveMod { id, name } => {
                self.pending = Some(PendingConfirm::new(Confirm::RemoveMod { id, name }));
            }
            Action::RemoveMod(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match profile::remove_mod(&self.data_root, &instance_id, &self.profile_id, &id) {
                    Ok(_) => {
                        let message = self.tf(
                            "profile.mod.removed",
                            &[("id", id), ("profile", self.profile_id.clone())],
                        );
                        self.log(Level::Ok, message);
                        self.reload_profile();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::RequestDeleteMod { id, name } => {
                self.pending = Some(PendingConfirm::new(Confirm::DeleteMod { id, name }));
            }
            Action::DeleteMod(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match modpack::delete(&self.data_root, &instance_id, &id) {
                    Ok(report) => {
                        let message = self.tf(
                            "mod.deleted",
                            &[("id", report.id), ("profiles", report.profiles.to_string())],
                        );
                        self.log(Level::Ok, message);
                        self.reload();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::OpenMod(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match modpack::open_folder(&self.data_root, &instance_id, &id) {
                    Ok(dir) => {
                        let message =
                            self.tf("mod.folder_opened", &[("path", dir.display().to_string())]);
                        self.log(Level::Info, message);
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::ExportMod(id) => self.open_mod_save_dialog(id),
            Action::AddMod(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match profile::add_mod(&self.data_root, &instance_id, &self.profile_id, &id) {
                    Ok(_) => {
                        let message = self.tf(
                            "profile.mod.added",
                            &[("id", id), ("profile", self.profile_id.clone())],
                        );
                        self.log(Level::Ok, message);
                        self.reload_profile();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::BrowseModFiles => self.open_files_dialog(),
            _ => {}
        }
    }

    fn apply_instance_action(&mut self, action: Action) {
        match action {
            Action::SelectInstance(id) => {
                if let Err(err) = config::set_active_instance(&self.data_root, &id) {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
                self.instance_id = Some(id);
                self.profile_id.clear();
                self.reload();
            }
            Action::CreateInstance => self.create_instance(),
            Action::RequestDeleteInstance(id, name) => {
                self.pending = Some(PendingConfirm::new(Confirm::DeleteInstance { id, name }));
            }
            Action::DeleteInstance(id) => match instance::delete(&self.data_root, &id) {
                Ok(()) => {
                    let message = self.tf("instance.deleted", &[("id", id.clone())]);
                    self.log(Level::Ok, message);
                    if self.instance_id.as_deref() == Some(id.as_str()) {
                        self.instance_id = None;
                    }
                    self.reload();
                }
                Err(err) => {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
            },
            Action::DetectSteam => match steam::detect_game(game::FH2_STEAM_APP_ID) {
                Ok(Some(install)) => {
                    self.new_instance_dir = install.game_dir.display().to_string();
                    if let Some(definition) = game::builtin(game::FH2_TERMINA_ID) {
                        self.apply_detected_game(definition);
                    }
                    if self.new_instance_name.trim().is_empty() {
                        let name = self.t("instance.default_name");
                        self.new_instance_name = name;
                    }
                    let message = self.t("instance.steam.detected");
                    self.log(Level::Info, message);
                }
                Ok(None) => {
                    let message = self.t("instance.steam.not_installed");
                    self.fail(message);
                }
                Err(err) => {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
            },
            Action::DetectGameFolder => self.detect_game_folder(),
            Action::DetectSteamGame => self.detect_steam_game(),
            Action::CancelInstanceForm => {
                self.show_instance_form = false;
                self.reset_instance_form();
            }
            Action::ShowInstanceForm => {
                if !self.show_instance_form && self.new_instance_name.trim().is_empty() {
                    let name = self.t("instance.default_name");
                    self.new_instance_name = name;
                }
                self.show_instance_form = true;
            }
            Action::BrowseGameDir => self.open_folder_dialog(),
            Action::OpenGameDir => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match instance::open_game_folder(&self.data_root, &instance_id) {
                    Ok(dir) => {
                        let message = self.tf(
                            "instance.folder.opened",
                            &[("path", dir.display().to_string())],
                        );
                        self.log(Level::Info, message);
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::ShowInstanceEdit => self.open_instance_edit(),
            Action::CancelInstanceEdit => self.show_instance_edit = false,
            Action::SaveInstanceEdit => self.save_instance_edit(),
            Action::BrowseInstanceDir => self.open_edit_folder_dialog(),
            Action::DetectEditSteam => self.detect_edit_steam(),
            Action::ApplyInstanceEdit {
                id,
                new_id,
                game_dir,
                steam_app_id,
            } => self.apply_instance_edit(&id, &new_id, &game_dir, steam_app_id),
            Action::MoveInstance { id, offset } => self.move_instance(&id, offset),
            _ => {}
        }
    }

    fn apply_profile_action(&mut self, action: Action) {
        match action {
            Action::SelectProfile(id) => {
                if id != self.profile_id {
                    self.show_profile_rename = false;
                    self.start_activate_profile(id);
                }
            }
            Action::CreateProfile => self.create_profile(),
            Action::ShowProfileRename(id) => self.start_rename_profile(&id),
            Action::RenameProfile => self.rename_profile(),
            Action::CancelProfileRename => self.show_profile_rename = false,
            Action::RequestDeleteProfile(id, name) => {
                self.pending = Some(PendingConfirm::new(Confirm::DeleteProfile { id, name }));
            }
            Action::DeleteProfile(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match profile::delete(&self.data_root, &instance_id, &id) {
                    Ok(()) => {
                        let message = self.tf("profile.deleted", &[("id", id)]);
                        self.log(Level::Ok, message);
                        self.reload();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::CancelProfileForm => self.reset_profile_form(),
            Action::SaveSnapshot => self.save_snapshot(),
            Action::SelectSnapshot(id) => self.snapshot_id = id,
            Action::RequestLoadSnapshot => self.request_load_snapshot(),
            Action::RequestRestoreProfile => self.request_restore_profile(),
            Action::ApplyLoadSnapshot(id) => self.apply_load_snapshot(&id),
            Action::ApplyRestoreProfile => self.apply_restore_profile(),
            Action::ApplyLoadFile(path) => self.apply_load_file(path),
            Action::BrowseProfileLoad => self.open_profile_dialog(ProfileFileAction::Load),
            Action::BrowseProfileExport => self.open_profile_save_dialog(),
            Action::BrowseProfileImport => self.open_profile_dialog(ProfileFileAction::Import),
            Action::ShowProfileForm => {
                self.show_profile_rename = false;
                self.show_profile_form = true;
                if self.new_profile_saveset_existing.is_empty() {
                    self.new_profile_saveset_existing = self
                        .current
                        .as_ref()
                        .and_then(|instance| instance.active_save_set.clone())
                        .filter(|id| self.save_sets.iter().any(|set| &set.id == id))
                        .or_else(|| self.save_sets.first().map(|set| set.id.clone()))
                        .unwrap_or_default();
                }
            }
            Action::ClearProfileSaveSet => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                let profile = self.profile_id.clone();
                match profile::set_save_set(&self.data_root, &instance_id, &profile, None) {
                    Ok(_) => {
                        let message = self.tf("profile.save_set.cleared", &[("profile", profile)]);
                        self.log(Level::Ok, message);
                        self.reload_profile();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            _ => {}
        }
    }

    fn apply_saveset_action(&mut self, action: Action) {
        match action {
            Action::SelectSaveSet(id) => {
                self.save_set_id = id;
                self.reload_save_backups();
            }
            Action::BackupSaveSet => self.backup_save_set(),
            Action::RequestRestoreBackup(backup) => {
                let name = self
                    .save_sets
                    .iter()
                    .find(|set| set.id == self.save_set_id)
                    .map(|set| set.name.clone())
                    .unwrap_or_else(|| self.save_set_id.clone());
                self.pending = Some(PendingConfirm::new(Confirm::RestoreSaves {
                    id: self.save_set_id.clone(),
                    name,
                    backup,
                }));
            }
            Action::RestoreBackup(backup) => self.restore_save_backup(&backup),
            Action::RequestFollowProfile => {
                self.pending = Some(PendingConfirm::new(Confirm::EnableFollowProfile));
            }
            Action::AdoptSaves => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                let name = self.t("saveset.original.name");
                match saveset::adopt(&self.data_root, &instance_id, &name) {
                    Ok(report) => {
                        let message = self.tf(
                            "saveset.adopted",
                            &[("id", report.save_set.id), ("name", report.save_set.name)],
                        );
                        self.log(Level::Ok, message);
                        self.reload();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::ActivateSaveSet(id) => self.saveset_activate(&id),
            Action::ShowSaveSetForm(kind) => {
                let selected = self
                    .save_sets
                    .iter()
                    .find(|set| set.id == self.save_set_id)
                    .cloned();
                let (name, set_id) = match kind {
                    SaveSetFormKind::Create => (String::new(), String::new()),
                    SaveSetFormKind::Clone => {
                        let Some(set) = selected else {
                            let message = self.t("saveset.select_required");
                            self.fail(message);
                            return;
                        };
                        let name =
                            self.tf("saveset.clone_default_name", &[("name", set.name.clone())]);
                        (name, set.id)
                    }
                    SaveSetFormKind::Rename => {
                        let Some(set) = selected else {
                            let message = self.t("saveset.select_required");
                            self.fail(message);
                            return;
                        };
                        (set.name, set.id)
                    }
                };
                self.saveset_form = Some(SaveSetForm {
                    kind,
                    name,
                    set_id,
                    focus_set: false,
                });
            }
            Action::CreateSaveSet(name) => self.create_saveset(&name),
            Action::CloneSaveSet { source, name } => self.clone_saveset(&source, &name),
            Action::RenameSaveSet { id, name } => self.rename_saveset(&id, &name),
            Action::RequestDeleteSaveSet(id) => {
                let name = self
                    .save_sets
                    .iter()
                    .find(|set| set.id == id)
                    .map(|set| set.name.clone())
                    .unwrap_or_else(|| id.clone());
                self.pending = Some(PendingConfirm::new(Confirm::DeleteSaveSet { id, name }));
            }
            Action::ConfirmDeleteSaveSet(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match saveset::delete(&self.data_root, &instance_id, &id) {
                    Ok(()) => {
                        let message = self.tf("saveset.deleted", &[("id", id)]);
                        self.log(Level::Ok, message);
                        self.reload();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::RequestDetachSaves => {
                self.pending = Some(PendingConfirm::new(Confirm::DetachSaves));
            }
            Action::ConfirmDetachSaves => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match saveset::detach(&self.data_root, &instance_id) {
                    Ok(report) => {
                        let message = self.tf("saveset.detached", &[("id", report.save_set)]);
                        self.log(Level::Ok, message);
                        self.reload();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::ExportSaveSet => self.open_saveset_save_dialog(),
            Action::BrowseSaveSetImport => self.open_saveset_import_dialog(),
            Action::OpenSaveSet(id) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match saveset::open_folder(&self.data_root, &instance_id, &id) {
                    Ok(dir) => {
                        let message =
                            self.tf("saveset.opened", &[("path", dir.display().to_string())]);
                        self.log(Level::Info, message);
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::SetSwitchMode(mode) => {
                let Some(instance_id) = self.instance_id.clone() else {
                    return;
                };
                match instance::set_profile_switch_saves(&self.data_root, &instance_id, mode) {
                    Ok(updated) => {
                        let message = self.tf(
                            "saveset.switch_mode.done",
                            &[(
                                "mode",
                                switch_mode_label(&self.translator, updated.profile_switch_saves),
                            )],
                        );
                        self.log(Level::Ok, message);
                        self.reload();
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.fail(message);
                    }
                }
            }
            Action::RequestLinkProfileSaveSet(save_set) => {
                if !self.confirm_save_set_switch {
                    self.link_profile_save_set(&save_set);
                    return;
                }
                if self.profile_id.is_empty() {
                    return;
                }
                self.pending = Some(PendingConfirm::new(Confirm::LinkProfileSaveSet {
                    save_set,
                }));
            }
            Action::LinkProfileSaveSet(save_set) => self.link_profile_save_set(&save_set),
            _ => {}
        }
    }
}
