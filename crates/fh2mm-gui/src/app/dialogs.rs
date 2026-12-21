use super::*;

// Native file dialogs and the reusable confirmation modal.

impl App {
    pub(in crate::app) fn request_restore(&mut self) {
        let Some(instance_id) = self.instance_id.clone() else {
            let message = self.t("activity.select_instance");
            self.fail(message);
            return;
        };
        match deploy::restore_plan(&self.data_root, &instance_id) {
            Ok(plan) => {
                if plan.removed.is_empty() && plan.restored.is_empty() {
                    let message = self.t("restore.nothing");
                    self.log(Level::Info, message);
                } else {
                    self.pending = Some(PendingConfirm::new(Confirm::Restore { plan }));
                }
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    /// Opens a native folder picker on its own thread so the window keeps
    /// drawing while the dialog is up.
    pub(in crate::app) fn open_folder_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(folder) = dialog.pick_folder() {
                let _ = tx.send(DialogResult::Folder(folder));
            }
        });
    }

    /// Opens a native folder picker for the edit-instance form.
    pub(in crate::app) fn open_edit_folder_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(folder) = dialog.pick_folder() {
                let _ = tx.send(DialogResult::EditFolder(folder));
            }
        });
    }

    /// Opens a multi-select archive picker on its own thread.
    pub(in crate::app) fn open_files_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.mod_archive");
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().add_filter(filter, &["zip", "7z", "rar"]);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(files) = dialog.pick_files() {
                let _ = tx.send(DialogResult::Files(files));
            }
        });
    }

    /// Opens a `.fh2profile` picker to load or import a profile file.
    pub(in crate::app) fn open_profile_dialog(&mut self, action: ProfileFileAction) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.profile_file");
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().add_filter(filter, &["fh2profile"]);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.pick_file() {
                let _ = tx.send(DialogResult::ProfileOpen { path, action });
            }
        });
    }

    /// Opens a native save dialog for exporting the active profile.
    pub(in crate::app) fn open_profile_save_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.profile_file");
        let suggested = if self.profile_id.is_empty() {
            "profile.fh2profile".to_string()
        } else {
            format!("{}.fh2profile", self.profile_id)
        };
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .add_filter(filter, &["fh2profile"])
                .set_file_name(suggested);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.save_file() {
                let _ = tx.send(DialogResult::ProfileSave(path));
            }
        });
    }

    /// Opens a native save dialog for exporting a mod as a `.zip`.
    pub(in crate::app) fn open_mod_save_dialog(&mut self, id: String) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.mod_zip");
        let suggested = format!("{id}.zip");
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .add_filter(filter, &["zip"])
                .set_file_name(suggested);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.save_file() {
                let _ = tx.send(DialogResult::ModSave { id, path });
            }
        });
    }

    /// Opens a native picker for importing a `.zip` save set.
    pub(in crate::app) fn open_saveset_import_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.save_set_zip");
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().add_filter(filter, &["zip"]);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.pick_file() {
                let _ = tx.send(DialogResult::SaveSetOpen(path));
            }
        });
    }

    /// Opens a native save dialog for exporting the selected save set.
    pub(in crate::app) fn open_saveset_save_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        if self.save_set_id.is_empty() {
            let message = self.t("saveset.select_required");
            self.fail(message);
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.save_set_zip");
        let suggested = self.suggested_saveset_file_name();
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .add_filter(filter, &["zip"])
                .set_file_name(suggested);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.save_file() {
                let _ = tx.send(DialogResult::SaveSetSave(path));
            }
        });
    }

    /// Opens a native save dialog for exporting the portable data.
    pub(in crate::app) fn open_data_export_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.data_zip");
        let suggested = transfer::export_file_name();
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .add_filter(filter, &["zip"])
                .set_file_name(suggested);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.save_file() {
                let _ = tx.send(DialogResult::DataExport(path));
            }
        });
    }

    /// Opens a native picker for a portable data ZIP.
    pub(in crate::app) fn open_data_import_zip_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let filter = self.t("dialog.filter.data_zip");
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().add_filter(filter, &["zip"]);
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.pick_file() {
                let _ = tx.send(DialogResult::DataImportSource(path));
            }
        });
    }

    /// Opens a native folder picker for a portable data folder.
    pub(in crate::app) fn open_data_import_dir_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let start = config::load(&self.data_root)
            .ok()
            .and_then(|config| config.last_dir);
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if let Some(dir) = start.filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(folder) = dialog.pick_folder() {
                let _ = tx.send(DialogResult::DataImportSource(folder));
            }
        });
    }

    /// `<instance>-<profile>-<set>-<stamp>.zip` for the selected set.
    pub(in crate::app) fn suggested_saveset_file_name(&self) -> String {
        let instance_name = self
            .current
            .as_ref()
            .map(|instance| instance.name.as_str())
            .unwrap_or_default();
        let profile_name = self
            .profiles
            .iter()
            .find(|profile| profile.id == self.profile_id)
            .map(|profile| profile.name.as_str())
            .unwrap_or(self.profile_id.as_str());
        let set_name = self
            .save_sets
            .iter()
            .find(|set| set.id == self.save_set_id)
            .map(|set| set.name.as_str())
            .unwrap_or(self.save_set_id.as_str());
        saveset::export_file_name(instance_name, profile_name, set_name)
    }

    pub(in crate::app) fn poll_dialog(&mut self, ctx: &egui::Context) {
        let result = match self.dialog.as_ref() {
            Some(rx) => match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(BUSY_REPAINT);
                    return;
                }
                Err(TryRecvError::Disconnected) => None,
            },
            None => return,
        };
        self.dialog = None;
        match result {
            Some(DialogResult::Folder(folder)) => {
                self.remember_dir(&folder);
                self.new_instance_dir = folder.display().to_string();
                self.detect_game_folder();
                if self.new_instance_name.trim().is_empty() {
                    let name = self.t("instance.default_name");
                    self.new_instance_name = name;
                }
            }
            Some(DialogResult::Files(files)) => {
                if let Some(parent) = files.first().and_then(|path| path.parent()) {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                for file in files {
                    self.queue_import(file);
                }
            }
            Some(DialogResult::ProfileOpen { path, action }) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                match action {
                    ProfileFileAction::Load => self.request_load_file(path),
                    ProfileFileAction::Import => self.import_profile(path),
                }
            }
            Some(DialogResult::ProfileSave(path)) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                self.export_profile(path);
            }
            Some(DialogResult::ModSave { id, path }) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                self.export_mod(&id, path);
            }
            Some(DialogResult::SaveSetSave(path)) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                self.export_saveset(path);
            }
            Some(DialogResult::SaveSetOpen(path)) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                self.import_saveset(path);
            }
            Some(DialogResult::EditFolder(folder)) => {
                self.remember_dir(&folder);
                self.edit_instance_location = folder.display().to_string();
            }
            Some(DialogResult::DataExport(path)) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                self.start_data_export(path);
            }
            Some(DialogResult::DataImportSource(path)) => {
                if let Some(parent) = path.parent() {
                    let parent = parent.to_path_buf();
                    self.remember_dir(&parent);
                }
                self.prepare_data_import(path);
            }
            None => {}
        }
    }

    pub(in crate::app) fn remember_dir(&mut self, dir: &Path) {
        if let Err(err) = config::set_last_dir(&self.data_root, dir) {
            let message = self.error_text(&err);
            self.log(Level::Warn, message);
        }
    }

    /// Draws the reusable modal. Returns `Some(true)` when the user confirms,
    /// `Some(false)` when they cancel, and `None` while it stays open.
    pub(in crate::app) fn draw_confirm(&mut self, ctx: &egui::Context) -> Option<bool> {
        let tr = self.translator.clone();
        let profile_name = self
            .profiles
            .iter()
            .find(|item| item.id == self.profile_id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| self.profile_id.clone());
        let pending = self.pending.as_mut()?;

        let (title, lines, note, confirm_label, typed_name) = match &pending.what {
            Confirm::Restore { plan } => (
                tr.t("restore.title"),
                vec![
                    tr.tf(
                        "restore.confirm.removed",
                        &[("count", plan.removed.len().to_string())],
                    ),
                    tr.tf(
                        "restore.confirm.restored",
                        &[("count", plan.restored.len().to_string())],
                    ),
                ],
                Some(tr.t("restore.confirm.note")),
                tr.t("restore.confirm.yes"),
                None,
            ),
            Confirm::RemoveMod { name, .. } => (
                tr.t("profile.mod.remove.confirm.title"),
                vec![tr.tf(
                    "profile.mod.remove.confirm.body",
                    &[("name", name.clone()), ("profile", profile_name)],
                )],
                None,
                tr.t("profile.mod.remove.confirm.yes"),
                None,
            ),
            Confirm::DeleteMod { id, name } => (
                tr.t("mod.delete.confirm.title"),
                vec![tr.tf(
                    "mod.delete.confirm.body",
                    &[("name", name.clone()), ("id", id.clone())],
                )],
                Some(tr.t("mod.delete.confirm.note")),
                tr.t("mod.delete.confirm.yes"),
                None,
            ),
            Confirm::DeleteProfile { id, name } => (
                tr.t("profile.delete.confirm.title"),
                vec![tr.tf(
                    "profile.delete.confirm.body",
                    &[("name", name.clone()), ("id", id.clone())],
                )],
                Some(tr.t("profile.delete.confirm.note")),
                tr.t("profile.delete.confirm.yes"),
                None,
            ),
            Confirm::DeleteInstance { id, name } => (
                tr.t("instance.delete.confirm.title"),
                vec![tr.tf(
                    "instance.delete.confirm.body",
                    &[("name", name.clone()), ("id", id.clone())],
                )],
                Some(tr.t("instance.delete.confirm.note")),
                tr.t("instance.delete.confirm.yes"),
                None,
            ),
            Confirm::DeleteSaveSet { id, name } => (
                tr.t("saveset.delete.confirm.title"),
                vec![tr.tf(
                    "saveset.delete.confirm.body",
                    &[("name", name.clone()), ("id", id.clone())],
                )],
                None,
                tr.t("saveset.delete.confirm.yes"),
                Some(name.clone()),
            ),
            Confirm::RestoreSaves { id, name, backup } => (
                tr.t("saveset.restore.confirm.title"),
                vec![tr.tf(
                    "saveset.restore.confirm.body",
                    &[
                        ("name", name.clone()),
                        ("id", id.clone()),
                        ("backup", backup.clone()),
                    ],
                )],
                Some(tr.t("saveset.restore.confirm.note")),
                tr.t("saveset.restore.confirm.yes"),
                None,
            ),
            Confirm::EnableFollowProfile => (
                tr.t("saveset.switch_mode.follow.confirm.title"),
                vec![tr.t("saveset.switch_mode.follow.confirm.body")],
                Some(tr.t("saveset.switch_mode.follow.confirm.note")),
                tr.t("saveset.switch_mode.follow.confirm.yes"),
                None,
            ),
            Confirm::LinkProfileSaveSet { save_set } => (
                tr.t("profile.save_set.confirm.title"),
                vec![tr.tf(
                    "profile.save_set.confirm.body",
                    &[
                        ("profile", profile_name.clone()),
                        ("save_set", save_set.clone()),
                    ],
                )],
                Some(tr.t("profile.save_set.confirm.note")),
                tr.t("profile.save_set.confirm.yes"),
                None,
            ),
            Confirm::DetachSaves => (
                tr.t("saveset.detach.confirm.title"),
                vec![tr.t("saveset.detach.confirm.body")],
                None,
                tr.t("saveset.detach.confirm.yes"),
                None,
            ),
            Confirm::EditInstance {
                id,
                new_id,
                old_dir,
                new_dir,
                ..
            } => {
                let mut lines = Vec::new();
                if new_id != id {
                    lines.push(tr.tf(
                        "instance.edit.confirm.id",
                        &[("old", id.clone()), ("new", new_id.clone())],
                    ));
                }
                if new_dir != old_dir {
                    lines.push(tr.tf(
                        "instance.edit.confirm.location",
                        &[("old", old_dir.clone()), ("new", new_dir.clone())],
                    ));
                }
                (
                    tr.t("instance.edit.confirm.title"),
                    lines,
                    Some(tr.t("instance.edit.confirm.note")),
                    tr.t("instance.edit.confirm.yes"),
                    None,
                )
            }
            Confirm::DiscardProfileChanges { profile, .. } => (
                tr.t("profile.snapshot.discard.title"),
                vec![tr.tf(
                    "profile.snapshot.discard.body",
                    &[("profile", profile.clone())],
                )],
                None,
                tr.t("profile.snapshot.discard.yes"),
                None,
            ),
        };

        let cancel_label = tr.t("common.cancel");
        let dont_ask_label = tr.t("confirm.dont_ask");
        let offer_dont_ask = matches!(&pending.what, Confirm::LinkProfileSaveSet { .. });
        let mut outcome = None;
        egui::Modal::new(egui::Id::unique("confirm-dialog")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading(title);
            ui.add_space(4.0);
            for line in &lines {
                ui.label(line);
            }
            if let Some(text) = &note {
                ui.label(RichText::new(text).weak());
            }

            let mut can_confirm = true;
            if let Some(expected) = &typed_name {
                ui.add_space(4.0);
                let prompt = tr.tf("confirm.type_name", &[("name", expected.clone())]);
                ui.label(prompt);
                let response =
                    ui.add(egui::TextEdit::singleline(&mut pending.typed).desired_width(320.0));
                if !pending.focus_set {
                    response.request_focus();
                    pending.focus_set = true;
                }
                can_confirm = pending.typed.trim() == expected;
            }

            if offer_dont_ask {
                ui.add_space(4.0);
                ui.checkbox(&mut pending.dont_ask_again, dont_ask_label);
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let cancel = ui.add(egui::Button::new(cancel_label));
                if !pending.focus_set {
                    cancel.request_focus();
                    pending.focus_set = true;
                }
                if cancel.clicked() {
                    outcome = Some(false);
                }
                if ui
                    .add_enabled(can_confirm, egui::Button::new(confirm_label))
                    .clicked()
                {
                    outcome = Some(true);
                }
            });
        });
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            outcome = Some(false);
        }
        outcome
    }
}

/// Adds the expected extension when the user did not type it in the save
/// dialog.
pub(in crate::app) fn ensure_extension(path: PathBuf, extension: &str) -> PathBuf {
    let has_extension = path
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(extension));
    if has_extension {
        path
    } else {
        path.with_extension(extension)
    }
}

pub(in crate::app) fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_extension_when_missing() {
        let path = ensure_extension(PathBuf::from("backup"), "zip");
        assert_eq!(path, PathBuf::from("backup.zip"));
    }

    #[test]
    fn keeps_an_existing_extension_case_insensitively() {
        let path = ensure_extension(PathBuf::from("backup.ZIP"), "zip");
        assert_eq!(path, PathBuf::from("backup.ZIP"));
    }

    #[test]
    fn falls_back_to_the_full_path_without_a_file_name() {
        assert_eq!(file_name(Path::new("")), "");
    }
}
