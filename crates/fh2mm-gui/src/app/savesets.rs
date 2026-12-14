use super::dialogs::ensure_extension;
use super::*;

/// Derives the id and display name of a save-set form.
///
/// `default_name` is used when `typed_name` is blank, which is how cloning
/// suggests a name. Returns the i18n key of the error when the result is
/// invalid or collides with an existing set.
pub(in crate::app) fn derive_saveset_form(
    typed_name: &str,
    default_name: Option<&str>,
    sets: &[SaveSet],
) -> Result<(String, String), &'static str> {
    let typed = typed_name.trim();
    let name = if typed.is_empty() {
        default_name.unwrap_or_default().trim()
    } else {
        typed
    };
    let Some(id) = paths::slugify(name) else {
        return Err("saveset.form.name_invalid");
    };
    if sets.iter().any(|set| set.id == id) {
        return Err("saveset.form.name_exists");
    }
    Ok((id, name.to_string()))
}

/// Keeps the current selection when it still exists, otherwise falls back to
/// the active set, the first set, or an empty id.
pub(in crate::app) fn choose_save_set_id(
    current: &str,
    active: Option<&str>,
    sets: &[SaveSet],
) -> String {
    if sets.iter().any(|set| set.id == current) {
        return current.to_string();
    }
    if let Some(active) = active.filter(|id| sets.iter().any(|set| set.id == *id)) {
        return active.to_string();
    }
    sets.first().map(|set| set.id.clone()).unwrap_or_default()
}

// Save set operations triggered from the interface.

impl App {
    pub(in crate::app) fn saveset_activate(&mut self, id: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        match saveset::activate(&self.data_root, &instance_id, id) {
            Ok(report) => {
                let message = self.tf("saveset.activated", &[("id", report.save_set)]);
                self.log(Level::Ok, message);
                if let Some(backup) = report.backup {
                    let message = self.tf(
                        "saveset.activate.backup",
                        &[("path", backup.display().to_string())],
                    );
                    self.log(Level::Info, message);
                }
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    /// Reloads the dated backups of the selected save set.
    pub(in crate::app) fn reload_save_backups(&mut self) {
        self.save_backups.clear();
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        if self.save_set_id.is_empty() {
            return;
        }
        match saveset::backups(&self.data_root, &instance_id, &self.save_set_id) {
            Ok(items) => self.save_backups = items,
            Err(err) => {
                let message = self.tf("saveset.backup.failed", &[("error", self.error_text(&err))]);
                self.log(Level::Warn, message);
            }
        }
    }

    pub(in crate::app) fn backup_save_set(&mut self) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        if self.save_set_id.is_empty() {
            return;
        }
        match saveset::backup(&self.data_root, &instance_id, &self.save_set_id) {
            Ok(report) => match report.backup {
                Some(path) => {
                    let message = self.tf(
                        "saveset.backup.done",
                        &[
                            ("path", path.display().to_string()),
                            ("files", report.files.to_string()),
                        ],
                    );
                    self.log(Level::Ok, message);
                }
                None => {
                    let message = self.t("saveset.backup.empty");
                    self.log(Level::Warn, message);
                }
            },
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
        self.reload_save_backups();
    }

    pub(in crate::app) fn restore_save_backup(&mut self, backup: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        if self.save_set_id.is_empty() {
            return;
        }
        match saveset::restore_backup(&self.data_root, &instance_id, &self.save_set_id, backup) {
            Ok(report) => {
                let message = self.tf(
                    "saveset.restore.done",
                    &[("id", report.backup), ("files", report.files.to_string())],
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

    pub(in crate::app) fn create_saveset(&mut self, name: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let typed = name.trim();
        if typed.is_empty() {
            let message = self.t("saveset.form.name_required");
            self.fail(message);
            return;
        }
        let (id, name) = match derive_saveset_form(typed, None, &self.save_sets) {
            Ok(form) => form,
            Err(key) => {
                let message = self.t(key);
                self.fail(message);
                return;
            }
        };
        match saveset::create(&self.data_root, &instance_id, &id, &name) {
            Ok(created) => {
                let message = self.tf(
                    "saveset.created",
                    &[("id", created.id.clone()), ("name", created.name)],
                );
                self.log(Level::Ok, message);
                self.save_set_id = created.id;
                self.saveset_form = None;
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn clone_saveset(&mut self, source: &str, name: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        if source.is_empty() {
            let message = self.t("saveset.select_required");
            self.fail(message);
            return;
        }
        let Some(source_name) = self
            .save_sets
            .iter()
            .find(|set| set.id == source)
            .map(|set| set.name.clone())
        else {
            let message = self.t("saveset.select_required");
            self.fail(message);
            return;
        };
        let fallback = self.tf("saveset.clone_default_name", &[("name", source_name)]);
        let (target, name) = match derive_saveset_form(name, Some(&fallback), &self.save_sets) {
            Ok(form) => form,
            Err(key) => {
                let message = self.t(key);
                self.fail(message);
                return;
            }
        };
        match saveset::clone(&self.data_root, &instance_id, source, &target, &name) {
            Ok(cloned) => {
                let message = self.tf(
                    "saveset.cloned",
                    &[
                        ("source", source.to_string()),
                        ("id", cloned.id.clone()),
                        ("name", cloned.name),
                    ],
                );
                self.log(Level::Ok, message);
                self.save_set_id = cloned.id;
                self.saveset_form = None;
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn rename_saveset(&mut self, id: &str, name: &str) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let name = name.trim();
        if id.is_empty() || name.is_empty() {
            let message = self.t("saveset.form.name_required");
            self.fail(message);
            return;
        }
        match saveset::rename(&self.data_root, &instance_id, id, name) {
            Ok(renamed) => {
                let message = self.tf(
                    "saveset.renamed",
                    &[("id", renamed.id), ("name", renamed.name)],
                );
                self.log(Level::Ok, message);
                self.saveset_form = None;
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn export_saveset(&mut self, path: PathBuf) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let id = self.save_set_id.clone();
        if id.is_empty() {
            let message = self.t("saveset.select_required");
            self.fail(message);
            return;
        }
        let path = ensure_extension(path, "zip");
        match saveset::export(&self.data_root, &instance_id, &id, &path, true) {
            Ok(report) => {
                let message = self.tf(
                    "saveset.exported",
                    &[
                        ("id", report.save_set),
                        ("path", report.path.display().to_string()),
                        ("files", report.files.to_string()),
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

    pub(in crate::app) fn import_saveset(&mut self, path: PathBuf) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        match saveset::import(&self.data_root, &instance_id, &path, None, None) {
            Ok(report) => {
                let message = self.tf(
                    "saveset.imported",
                    &[
                        ("id", report.save_set.id.clone()),
                        ("name", report.save_set.name),
                        ("files", report.files.to_string()),
                    ],
                );
                self.log(Level::Ok, message);
                self.save_set_id = report.save_set.id;
                self.reload();
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(id: &str, name: &str) -> SaveSet {
        SaveSet {
            id: id.to_string(),
            name: name.to_string(),
            created_at: String::new(),
        }
    }

    #[test]
    fn derives_the_id_from_the_name() {
        assert_eq!(
            derive_saveset_form("Campaign One", None, &[]),
            Ok(("campaign-one".to_string(), "Campaign One".to_string()))
        );
    }

    #[test]
    fn trims_the_display_name() {
        assert_eq!(
            derive_saveset_form("  New Game  ", None, &[]),
            Ok(("new-game".to_string(), "New Game".to_string()))
        );
    }

    #[test]
    fn rejects_empty_and_symbol_only_names() {
        for name in ["", "   ", "!!!", "---"] {
            assert_eq!(
                derive_saveset_form(name, None, &[]),
                Err("saveset.form.name_invalid")
            );
        }
    }

    #[test]
    fn rejects_duplicate_derived_ids() {
        let existing = [set("campaign-one", "Campaign One")];

        assert_eq!(
            derive_saveset_form("Campaign ONE", None, &existing),
            Err("saveset.form.name_exists")
        );
    }

    #[test]
    fn uses_the_default_name_when_the_field_is_empty() {
        assert_eq!(
            derive_saveset_form("", Some("Run (copia)"), &[]),
            Ok(("run-copia".to_string(), "Run (copia)".to_string()))
        );
    }

    #[test]
    fn typed_name_wins_over_the_default_name() {
        assert_eq!(
            derive_saveset_form("Second Run", Some("Run (copia)"), &[]),
            Ok(("second-run".to_string(), "Second Run".to_string()))
        );
    }

    #[test]
    fn non_ascii_letters_become_hyphens_or_are_rejected() {
        assert_eq!(
            derive_saveset_form("Campaña", None, &[]),
            Ok(("campa-a".to_string(), "Campaña".to_string()))
        );
        assert_eq!(
            derive_saveset_form("Моя игра", None, &[]),
            Err("saveset.form.name_invalid")
        );
    }

    #[test]
    fn rejects_a_duplicate_default_name() {
        let existing = [set("run-copia", "Run (copia)")];

        assert_eq!(
            derive_saveset_form("", Some("Run (copia)"), &existing),
            Err("saveset.form.name_exists")
        );
    }

    #[test]
    fn keeps_the_current_selection_when_it_exists() {
        let sets = [set("first", "First"), set("second", "Second")];

        assert_eq!(choose_save_set_id("second", Some("first"), &sets), "second");
    }

    #[test]
    fn falls_back_to_the_active_set() {
        let sets = [set("first", "First"), set("second", "Second")];

        assert_eq!(
            choose_save_set_id("missing", Some("second"), &sets),
            "second"
        );
    }

    #[test]
    fn falls_back_to_the_first_set() {
        let sets = [set("first", "First"), set("second", "Second")];

        assert_eq!(choose_save_set_id("missing", Some("gone"), &sets), "first");
    }

    #[test]
    fn returns_an_empty_id_without_sets() {
        assert_eq!(choose_save_set_id("missing", Some("active"), &[]), "");
    }
}
