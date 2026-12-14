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
            Ok(definition) => self.apply_detected_game(definition),
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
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
