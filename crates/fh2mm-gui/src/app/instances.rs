use super::*;

// Instance creation and game detection.

impl App {
    /// Fills the wizard with a detected or built-in game definition.
    pub(in crate::app) fn apply_detected_game(&mut self, definition: GameDefinition) {
        self.new_game_id = definition.id.clone();
        self.new_game_name = definition.name.clone();
        self.new_game_exe = definition.exe.clone();
        self.new_steam_app_id = definition
            .steam_app_id
            .map(|id| id.to_string())
            .unwrap_or_default();
        if self.new_instance_name.trim().is_empty() {
            self.new_instance_name = definition.name.clone();
        }
        let engine = self.t(definition.engine.i18n_key());
        let message = self.tf("game.wizard.detected", &[("engine", engine)]);
        self.log(Level::Info, message);
        self.draft_game = Some(definition);
    }

    pub(in crate::app) fn detect_game_folder(&mut self) {
        let dir_text = self.new_instance_dir.trim().to_string();
        if dir_text.is_empty() {
            let message = self.t("instance.form.dir_required");
            self.fail(message);
            return;
        }
        let dir = Path::new(&dir_text);
        if !dir.is_dir() {
            let message = self.t("instance.form.dir_required");
            self.fail(message);
            return;
        }
        match game::detect(&self.data_root, dir) {
            Ok(mut definition) => {
                self.apply_steam_lookup(&mut definition, Some(dir));
                self.apply_detected_game(definition);
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    /// Fills the Steam AppID (and the Steam name for folder-derived drafts)
    /// from the local Steam manifests.
    fn apply_steam_lookup(&mut self, definition: &mut GameDefinition, dir: Option<&Path>) {
        if definition.steam_app_id.is_some() {
            return;
        }
        let found = dir
            .and_then(|dir| steam::detect_app_by_dir(dir).ok().flatten())
            .or_else(|| steam::detect_app_by_name(&definition.name).ok().flatten());
        let Some(app) = found else {
            return;
        };
        definition.steam_app_id = Some(app.app_id);
        let folder_name = dir
            .and_then(|dir| dir.file_name())
            .and_then(|name| name.to_str());
        let derived_from_folder = folder_name
            .is_some_and(|folder| folder.trim().eq_ignore_ascii_case(definition.name.trim()));
        if derived_from_folder && !app.name.trim().is_empty() {
            let old_name = definition.name.clone();
            let old_slug = paths::slugify(&old_name);
            definition.name = app.name.clone();
            if old_slug.as_deref() == Some(definition.id.as_str())
                && let Some(new_id) = paths::slugify(&app.name)
            {
                definition.id = new_id;
            }
        }
        let message = self.tf(
            "game.wizard.steam.app_found",
            &[("id", app.app_id.to_string())],
        );
        self.log(Level::Info, message);
    }

    pub(in crate::app) fn detect_steam_game(&mut self) {
        let app_id_text = self.new_steam_app_id.trim().to_string();
        if !app_id_text.is_empty() {
            let app_id = match app_id_text.parse::<u32>() {
                Ok(value) => value,
                Err(_) => {
                    let message = self.t("game.wizard.app_id_invalid");
                    self.fail(message);
                    return;
                }
            };
            match steam::detect_app_by_id(app_id) {
                Ok(Some(app)) => {
                    self.new_game_name = app.name.clone();
                    let message = self.tf("game.wizard.steam.name_found", &[("name", app.name)]);
                    self.log(Level::Info, message);
                }
                Ok(None) => {
                    let message = self.t("game.wizard.steam.not_found");
                    self.fail(message);
                }
                Err(err) => {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
            }
            return;
        }
        let name = self.new_game_name.trim().to_string();
        if !name.is_empty() {
            match steam::detect_app_by_name(&name) {
                Ok(Some(app)) => {
                    self.new_steam_app_id = app.app_id.to_string();
                    let message = self.tf(
                        "game.wizard.steam.app_found",
                        &[("id", app.app_id.to_string())],
                    );
                    self.log(Level::Info, message);
                }
                Ok(None) => {
                    let message = self.t("game.wizard.steam.not_found");
                    self.fail(message);
                }
                Err(err) => {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
            }
            return;
        }
        let dir_text = self.new_instance_dir.trim().to_string();
        if !dir_text.is_empty() {
            match steam::detect_app_by_dir(Path::new(&dir_text)) {
                Ok(Some(app)) => {
                    self.new_steam_app_id = app.app_id.to_string();
                    self.new_game_name = app.name.clone();
                    let message = self.tf(
                        "game.wizard.steam.app_found",
                        &[("id", app.app_id.to_string())],
                    );
                    self.log(Level::Info, message);
                }
                Ok(None) => {
                    let message = self.t("game.wizard.steam.not_found");
                    self.fail(message);
                }
                Err(err) => {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
            }
            return;
        }
        let message = self.t("game.wizard.steam.need_input");
        self.fail(message);
    }

    pub(in crate::app) fn create_instance(&mut self) {
        let name = self.new_instance_name.trim().to_string();
        let dir_text = self.new_instance_dir.trim().to_string();
        if name.is_empty() {
            let message = self.t("instance.form.name_required");
            self.fail(message);
            return;
        }
        if dir_text.is_empty() {
            let message = self.t("instance.form.dir_required");
            self.fail(message);
            return;
        }
        let dir = Path::new(&dir_text);

        let mut definition = match self.draft_game.clone() {
            Some(definition) => definition,
            None => match game::detect(&self.data_root, dir) {
                Ok(definition) => definition,
                Err(err) => {
                    let message = self.error_text(&err);
                    self.fail(message);
                    return;
                }
            },
        };

        let game_name = self.new_game_name.trim();
        if !game_name.is_empty() {
            definition.name = game_name.to_string();
        }
        let id_text = self.new_game_id.trim();
        let game_id = if id_text.is_empty() {
            paths::slugify(&definition.name)
        } else {
            Some(id_text.to_string())
        };
        let Some(game_id) = game_id.and_then(|id| paths::validate_id(&id).ok().map(str::to_string))
        else {
            let message = self.t("game.wizard.id_required");
            self.fail(message);
            return;
        };
        definition.id = game_id.clone();

        let exe = self.new_game_exe.trim();
        if exe.is_empty() {
            let message = self.t("game.wizard.exe_required");
            self.fail(message);
            return;
        }
        definition.exe = exe.to_string();

        let app_id = self.new_steam_app_id.trim();
        definition.steam_app_id = if app_id.is_empty() {
            None
        } else {
            match app_id.parse::<u32>() {
                Ok(value) => Some(value),
                Err(_) => {
                    let message = self.t("game.wizard.app_id_invalid");
                    self.fail(message);
                    return;
                }
            }
        };
        if definition.steam_app_id.is_none() {
            let found = steam::detect_app_by_name(&definition.name)
                .ok()
                .flatten()
                .or_else(|| steam::detect_app_by_dir(dir).ok().flatten());
            if let Some(app) = found {
                definition.steam_app_id = Some(app.app_id);
            }
        }

        let existing = game::load(&self.data_root, &game_id).ok();
        if existing.as_ref() != Some(&definition) {
            if let Err(err) = definition.write(&self.data_root) {
                let message = self.error_text(&err);
                self.fail(message);
                return;
            }
            let message = self.tf("game.wizard.saved", &[("id", game_id.clone())]);
            self.log(Level::Ok, message);
        }

        let default_profile_name = self.t("profile.default_name");
        match instance::create_named_for_game(
            &self.data_root,
            &name,
            dir,
            &game_id,
            &default_profile_name,
        ) {
            Ok(created) => {
                if let Err(err) = config::set_active_instance(&self.data_root, &created.id) {
                    let message = self.error_text(&err);
                    self.fail(message);
                }
                let message = self.tf(
                    "instance.created",
                    &[
                        ("id", created.id.clone()),
                        ("path", created.game_dir.display().to_string()),
                    ],
                );
                self.log(Level::Ok, message);
                let original_name = self.t("saveset.original.name");
                match saveset::adopt(&self.data_root, &created.id, &original_name) {
                    Ok(report) => {
                        let message = self.tf(
                            "saveset.adopted",
                            &[("id", report.save_set.id), ("name", report.save_set.name)],
                        );
                        self.log(Level::Ok, message);
                    }
                    Err(err) => {
                        let message = self.error_text(&err);
                        self.log(Level::Warn, message);
                    }
                }
                self.instance_id = Some(created.id);
                self.show_instance_form = false;
                self.reset_instance_form();
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn open_instance_edit(&mut self) {
        let Some(instance) = self.current.as_ref() else {
            return;
        };
        self.show_instance_edit = true;
        self.edit_instance_id = instance.id.clone();
        self.edit_instance_location = instance.game_dir.display().to_string();
        self.edit_instance_new_id = instance.id.clone();
        self.edit_instance_steam_app_id = instance
            .steam_app_id
            .map(|id| id.to_string())
            .unwrap_or_default();
    }

    pub(in crate::app) fn save_instance_edit(&mut self) {
        let id = self.edit_instance_id.clone();
        if id.is_empty() {
            return;
        }
        let new_id = self.edit_instance_new_id.trim().to_string();
        if paths::validate_id(&new_id).is_err() {
            let message = self.t("instance.edit.invalid_id");
            self.fail(message);
            return;
        }
        let location = self.edit_instance_location.trim().to_string();
        if location.is_empty() {
            let message = self.t("instance.form.dir_required");
            self.fail(message);
            return;
        }
        let app_id_text = self.edit_instance_steam_app_id.trim().to_string();
        let steam_app_id = if app_id_text.is_empty() {
            None
        } else {
            match app_id_text.parse::<u32>() {
                Ok(value) => Some(value),
                Err(_) => {
                    let message = self.t("game.wizard.app_id_invalid");
                    self.fail(message);
                    return;
                }
            }
        };
        let Some(instance) = self.current.as_ref() else {
            return;
        };
        let old_dir = instance.game_dir.display().to_string();
        let old_steam = instance.steam_app_id;
        let location_changed = !paths::paths_equal(Path::new(&old_dir), Path::new(&location));
        if location_changed || new_id != id {
            self.pending = Some(PendingConfirm::new(Confirm::EditInstance {
                id,
                new_id,
                old_dir,
                new_dir: location,
                steam_app_id,
            }));
        } else if old_steam != steam_app_id {
            self.apply_instance_edit(&id, &new_id, &location, steam_app_id);
        } else {
            self.show_instance_edit = false;
        }
    }

    pub(in crate::app) fn apply_instance_edit(
        &mut self,
        id: &str,
        new_id: &str,
        game_dir: &str,
        steam_app_id: Option<u32>,
    ) {
        let dir = PathBuf::from(game_dir.trim());
        let mut working = id.to_string();
        let result: fh2mm_core::Result<()> = (|| {
            let instance = instance::load(&self.data_root, id)?;
            if !paths::paths_equal(&instance.game_dir, &dir) {
                instance::set_game_dir(&self.data_root, id, &dir)?;
            }
            if new_id != id {
                instance::rename_id(&self.data_root, id, new_id)?;
                working = new_id.to_string();
            }
            instance::set_steam_app_id(&self.data_root, &working, steam_app_id)?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                let message = self.tf("instance.edit.done", &[("id", working.clone())]);
                self.log(Level::Ok, message);
                self.instance_id = Some(working);
                self.show_instance_edit = false;
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
                self.reload();
            }
        }
    }

    pub(in crate::app) fn detect_edit_steam(&mut self) {
        let location = self.edit_instance_location.trim().to_string();
        let by_dir = if location.is_empty() {
            None
        } else {
            steam::detect_app_by_dir(Path::new(&location))
                .ok()
                .flatten()
        };
        let found = by_dir.or_else(|| {
            self.current_game
                .as_ref()
                .and_then(|definition| steam::detect_app_by_name(&definition.name).ok().flatten())
        });
        match found {
            Some(app) => {
                self.edit_instance_steam_app_id = app.app_id.to_string();
                let message = self.tf(
                    "game.wizard.steam.app_found",
                    &[("id", app.app_id.to_string())],
                );
                self.log(Level::Info, message);
            }
            None => {
                let message = self.t("game.wizard.steam.not_found");
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn move_instance(&mut self, id: &str, offset: isize) {
        let mut ids: Vec<String> = self.instances.iter().map(|item| item.id.clone()).collect();
        let Some(position) = ids.iter().position(|item| item == id) else {
            return;
        };
        let target = position as isize + offset;
        if target < 0 || target as usize >= ids.len() {
            return;
        }
        ids.swap(position, target as usize);
        match config::set_instance_order(&self.data_root, &ids) {
            Ok(order) => instance::sort_by_order(&mut self.instances, &order),
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn reset_instance_form(&mut self) {
        self.new_instance_name.clear();
        self.new_instance_dir.clear();
        self.new_game_id.clear();
        self.new_game_name.clear();
        self.new_game_exe.clear();
        self.new_steam_app_id.clear();
        self.draft_game = None;
    }
}
