use super::dialogs::ensure_extension;
use super::*;

// Profile operations: snapshots, files and save set links.

impl App {
    pub(in crate::app) fn save_snapshot(&mut self) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        if self.profile_id.is_empty() {
            let message = self.t("profile.snapshot.select_required");
            self.fail(message);
            return;
        }
        let name = self.snapshot_name.trim().to_string();
        let name = if name.is_empty() {
            None
        } else {
            Some(name.as_str())
        };
        match snapshot::save(&self.data_root, &instance_id, &self.profile_id, name) {
            Ok(info) => {
                let snapshot_id = info.id.clone();
                let message = if info.automatic {
                    self.tf(
                        "profile.snapshot.saved_auto",
                        &[("id", snapshot_id.clone())],
                    )
                } else {
                    self.tf(
                        "profile.snapshot.saved",
                        &[("name", info.name), ("id", snapshot_id.clone())],
                    )
                };
                self.log(Level::Ok, message);
                self.snapshot_name.clear();
                self.snapshot_id = snapshot_id;
                self.reload_profile();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn request_load_snapshot(&mut self) {
        let id = self.snapshot_id.clone();
        if id.is_empty() {
            let message = self.t("profile.snapshot.select_required");
            self.fail(message);
            return;
        }
        if self.dirty {
            self.pending = Some(PendingConfirm::new(Confirm::DiscardProfileChanges {
                profile: self.profile_display_name(),
                action: DiscardAction::LoadSnapshot(id),
            }));
        } else {
            self.apply_load_snapshot(&id);
        }
    }

    pub(in crate::app) fn apply_load_snapshot(&mut self, snapshot_id: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let name = self
            .snapshots
            .iter()
            .find(|info| info.id == snapshot_id)
            .map(|info| self.snapshot_name(info))
            .unwrap_or_else(|| snapshot_id.to_string());
        match snapshot::apply(&self.data_root, &instance_id, &self.profile_id, snapshot_id) {
            Ok(_) => {
                let message = self.tf(
                    "profile.snapshot.loaded",
                    &[("name", name), ("profile", self.profile_id.clone())],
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

    pub(in crate::app) fn request_restore_profile(&mut self) {
        if self.snapshots.is_empty() {
            let message = self.tf(
                "profile.snapshot.none_to_restore",
                &[("profile", self.profile_display_name())],
            );
            self.fail(message);
            return;
        }
        if self.dirty {
            self.pending = Some(PendingConfirm::new(Confirm::DiscardProfileChanges {
                profile: self.profile_display_name(),
                action: DiscardAction::RestoreProfile,
            }));
        } else {
            self.apply_restore_profile();
        }
    }

    pub(in crate::app) fn apply_restore_profile(&mut self) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        match snapshot::restore_last(&self.data_root, &instance_id, &self.profile_id) {
            Ok(Some(info)) => {
                let name = self.snapshot_name(&info);
                let message = self.tf(
                    "profile.snapshot.restored",
                    &[
                        ("profile", self.profile_display_name()),
                        ("name", name),
                        ("id", info.id),
                    ],
                );
                self.log(Level::Ok, message);
                self.reload_profile();
            }
            Ok(None) => {
                let message = self.tf(
                    "profile.snapshot.none_to_restore",
                    &[("profile", self.profile_display_name())],
                );
                self.fail(message);
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn request_load_file(&mut self, path: PathBuf) {
        if self.dirty {
            self.pending = Some(PendingConfirm::new(Confirm::DiscardProfileChanges {
                profile: self.profile_display_name(),
                action: DiscardAction::LoadFile(path),
            }));
        } else {
            self.apply_load_file(path);
        }
    }

    pub(in crate::app) fn apply_load_file(&mut self, path: PathBuf) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        match profile::load_file(&self.data_root, &instance_id, &self.profile_id, &path) {
            Ok(report) => {
                let message = self.tf(
                    "profile.snapshot.loaded_file",
                    &[
                        ("profile", report.profile.name),
                        ("path", path.display().to_string()),
                    ],
                );
                self.log(Level::Ok, message);
                self.log_skipped_mods(&report.skipped_mods);
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn export_profile(&mut self, path: PathBuf) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        if self.profile_id.is_empty() {
            let message = self.t("profile.snapshot.select_required");
            self.fail(message);
            return;
        }
        let path = ensure_extension(path, "fh2profile");
        match profile::export(&self.data_root, &instance_id, &self.profile_id, &path, true) {
            Ok(report) => {
                let message = self.tf(
                    "profile.exported",
                    &[
                        ("profile", report.profile),
                        ("path", report.path.display().to_string()),
                    ],
                );
                self.log(Level::Ok, message);
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn import_profile(&mut self, path: PathBuf) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        match profile::import(&self.data_root, &instance_id, &path, None, None) {
            Ok(report) => {
                let message = self.tf(
                    "profile.imported",
                    &[("name", report.profile.name), ("id", report.profile.id)],
                );
                self.log(Level::Ok, message);
                self.log_skipped_mods(&report.skipped_mods);
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn log_skipped_mods(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let message = self.tf("profile.import_skipped", &[("ids", ids.join(", "))]);
        self.log(Level::Warn, message);
        let hint = self.t("profile.import_hint");
        self.log(Level::Info, hint);
    }

    pub(in crate::app) fn profile_display_name(&self) -> String {
        self.profiles
            .iter()
            .find(|item| item.id == self.profile_id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| self.profile_id.clone())
    }

    pub(in crate::app) fn snapshot_name(&self, info: &SnapshotInfo) -> String {
        if info.automatic {
            self.t("profile.snapshot.automatic")
        } else {
            info.name.clone()
        }
    }

    pub(in crate::app) fn snapshot_label(&self, info: &SnapshotInfo) -> String {
        self.tf(
            "profile.snapshot.item",
            &[
                ("date", info.created_at.clone()),
                ("name", self.snapshot_name(info)),
                ("mods", info.mods.to_string()),
            ],
        )
    }

    pub(in crate::app) fn reset_profile_form(&mut self) {
        self.show_profile_form = false;
        self.new_profile_name.clear();
        self.new_profile_saveset = ProfileSaveSetChoice::Keep;
        self.new_profile_saveset_name.clear();
        self.new_profile_saveset_existing.clear();
    }

    pub(in crate::app) fn create_profile(&mut self) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let name = self.new_profile_name.trim().to_string();
        let Some(id) = paths::slugify(&name) else {
            let message = self.t("profile.form.name_invalid");
            self.fail(message);
            return;
        };

        let follow = self
            .current
            .as_ref()
            .map(|instance| instance.profile_switch_saves == ProfileSwitchSaves::FollowProfile)
            .unwrap_or(false);
        let choice = if follow {
            self.new_profile_saveset
        } else {
            ProfileSaveSetChoice::Keep
        };
        let plan = match self.profile_save_set_plan(choice, &name) {
            Ok(plan) => plan,
            Err(key) => {
                let message = self.t(key);
                self.fail(message);
                return;
            }
        };

        match profile::create(&self.data_root, &instance_id, &id, &name) {
            Ok(created) => {
                let message = self.tf("profile.created_select", &[("id", created.id.clone())]);
                self.log(Level::Ok, message);
                if let Some(plan) = plan {
                    self.apply_profile_save_set_plan(&instance_id, &created.id, plan);
                }
                self.reset_profile_form();
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    /// Validates the save set choice of the profile form and turns it into the
    /// work to do after the profile exists.
    pub(in crate::app) fn profile_save_set_plan(
        &self,
        choice: ProfileSaveSetChoice,
        profile_name: &str,
    ) -> Result<Option<SaveSetPlan>, &'static str> {
        match choice {
            ProfileSaveSetChoice::Keep => Ok(None),
            ProfileSaveSetChoice::New | ProfileSaveSetChoice::CloneActive => {
                let typed = self.new_profile_saveset_name.trim();
                let name = if typed.is_empty() {
                    profile_name.to_string()
                } else {
                    typed.to_string()
                };
                let Some(id) = paths::slugify(&name) else {
                    return Err("profile.form.saves_name_invalid");
                };
                if self.save_sets.iter().any(|set| set.id == id) {
                    return Err("profile.save_set.form.id_exists");
                }
                if choice == ProfileSaveSetChoice::CloneActive {
                    let Some(source) = self
                        .current
                        .as_ref()
                        .and_then(|instance| instance.active_save_set.clone())
                    else {
                        return Err("profile.save_set.form.no_active");
                    };
                    Ok(Some(SaveSetPlan::Clone { source, id, name }))
                } else {
                    Ok(Some(SaveSetPlan::Create { id, name }))
                }
            }
            ProfileSaveSetChoice::Existing => {
                let id = self.new_profile_saveset_existing.clone();
                if id.is_empty() || !self.save_sets.iter().any(|set| set.id == id) {
                    return Err("saveset.select_required");
                }
                Ok(Some(SaveSetPlan::Link(id)))
            }
        }
    }

    pub(in crate::app) fn apply_profile_save_set_plan(
        &mut self,
        instance_id: &str,
        profile_id: &str,
        plan: SaveSetPlan,
    ) {
        let set_id = match plan {
            SaveSetPlan::Create { id, name } => {
                match saveset::create(&self.data_root, instance_id, &id, &name) {
                    Ok(created) => {
                        let message = self.tf(
                            "saveset.created",
                            &[("id", created.id.clone()), ("name", created.name)],
                        );
                        self.log(Level::Ok, message);
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.log(Level::Warn, message);
                        return;
                    }
                }
                id
            }
            SaveSetPlan::Clone { source, id, name } => {
                match saveset::clone(&self.data_root, instance_id, &source, &id, &name) {
                    Ok(cloned) => {
                        let message = self.tf(
                            "saveset.cloned",
                            &[
                                ("source", source),
                                ("name", cloned.name),
                                ("id", cloned.id.clone()),
                            ],
                        );
                        self.log(Level::Ok, message);
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.log(Level::Warn, message);
                        return;
                    }
                }
                id
            }
            SaveSetPlan::Link(id) => id,
        };

        match profile::set_save_set(&self.data_root, instance_id, profile_id, Some(&set_id)) {
            Ok(_) => {
                let message = self.tf(
                    "profile.save_set.linked",
                    &[("profile", profile_id.to_string()), ("save_set", set_id)],
                );
                self.log(Level::Ok, message);
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.log(Level::Warn, message);
            }
        }
    }

    /// Links the active profile to a save set. When the profile is already the
    /// active one and the instance follows the profile's set, the game saves
    /// switch now; the core backs them up first.
    pub(in crate::app) fn link_profile_save_set(&mut self, save_set: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let profile = self.profile_id.clone();
        if profile.is_empty() {
            return;
        }

        match profile::set_save_set(&self.data_root, &instance_id, &profile, Some(save_set)) {
            Ok(_) => {
                let message = self.tf(
                    "profile.save_set.linked",
                    &[
                        ("profile", profile.clone()),
                        ("save_set", save_set.to_string()),
                    ],
                );
                self.log(Level::Ok, message);
                self.switch_saves_after_link(&instance_id, &profile, save_set);
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn switch_saves_after_link(
        &mut self,
        instance_id: &str,
        profile: &str,
        save_set: &str,
    ) {
        let Some(instance) = &self.current else {
            return;
        };
        let follow = instance.profile_switch_saves == ProfileSwitchSaves::FollowProfile;
        let active_profile = instance.active_profile.clone();
        let active_set = instance.active_save_set.clone();
        if !follow || active_profile != profile || active_set.as_deref() == Some(save_set) {
            return;
        }

        match profile::activate(&self.data_root, instance_id, profile) {
            Ok(report) => {
                if let Some(switched) = report.save_set {
                    let message = self.tf("profile.activate.saves", &[("id", switched.save_set)]);
                    self.log(Level::Ok, message);
                    if let Some(backup) = switched.backup {
                        let message = self.tf(
                            "profile.activate.backup",
                            &[("path", backup.display().to_string())],
                        );
                        self.log(Level::Info, message);
                    }
                }
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    /// Opens the rename form with the chosen profile's name prefilled.
    pub(in crate::app) fn start_rename_profile(&mut self, profile_id: &str) {
        if let Some(item) = self.profiles.iter().find(|item| item.id == profile_id) {
            self.rename_profile_id = item.id.clone();
            self.rename_profile_name = item.name.clone();
            self.show_profile_form = false;
            self.show_profile_rename = true;
        }
    }

    pub(in crate::app) fn rename_profile(&mut self) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let id = self.rename_profile_id.clone();
        let name = self.rename_profile_name.trim().to_string();
        if name.is_empty() {
            let message = self.t("profile.form.name_invalid");
            self.fail(message);
            return;
        }

        match profile::rename(&self.data_root, &instance_id, &id, &name) {
            Ok(renamed) => {
                let message = self.tf(
                    "profile.renamed",
                    &[("id", renamed.id), ("name", renamed.name)],
                );
                self.log(Level::Ok, message);
                self.show_profile_rename = false;
                self.rename_profile_id.clear();
                self.reload_profile();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }
}
