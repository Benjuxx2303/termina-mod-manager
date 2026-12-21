use super::dialogs::ensure_extension;
use super::*;

// Portable data export/import and its confirmation modal.

/// Preview of a data source waiting for the user to pick categories.
pub(in crate::app) struct DataImportModal {
    pub(in crate::app) source: PathBuf,
    pub(in crate::app) summary: DataSummary,
    pub(in crate::app) selection: DataCategories,
}

impl App {
    /// Runs `work` in a worker thread using the shared job slot, without
    /// requiring a selected instance.
    pub(in crate::app) fn start_data_job(
        &mut self,
        label: String,
        work: impl FnOnce(&Path, &Translator) -> std::result::Result<String, String> + Send + 'static,
    ) {
        if self.job.is_some() {
            let message = self.t("activity.busy");
            self.fail(message);
            return;
        }
        let data_root = self.data_root.clone();
        let translator = self.translator.clone();
        let (tx, rx) = mpsc::channel();
        self.job = Some(JobHandle {
            label: label.clone(),
            rx,
        });
        self.error = None;
        let started = self.tf("activity.started_job", &[("label", label)]);
        self.log(Level::Info, started);
        std::thread::spawn(move || {
            let result = work(&data_root, &translator);
            let _ = tx.send(Msg::Done(result));
        });
    }

    pub(in crate::app) fn start_data_export(&mut self, path: PathBuf) {
        let path = ensure_extension(path, "zip");
        let label = self.t("job.export_data");
        self.start_data_job(label, move |data_root, tr| {
            let report =
                transfer::export(data_root, &path).map_err(|err| tr.error_message(&err))?;
            Ok(tr.tf(
                "data.exported",
                &[
                    ("path", report.path.display().to_string()),
                    ("files", report.files.to_string()),
                ],
            ))
        });
    }

    pub(in crate::app) fn prepare_data_import(&mut self, source: PathBuf) {
        match transfer::inspect_source(&source) {
            Ok(summary) if summary.is_empty() => {
                let message = self.t("data.import.empty");
                self.fail(message);
            }
            Ok(summary) => {
                let selection = summary.present();
                self.data_import = Some(DataImportModal {
                    source,
                    summary,
                    selection,
                });
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }

    pub(in crate::app) fn run_data_import(&mut self, source: PathBuf, categories: DataCategories) {
        let label = self.t("job.import_data");
        self.start_data_job(label, move |data_root, tr| {
            let report = transfer::import_data(data_root, &source, categories)
                .map_err(|err| tr.error_message(&err))?;
            let mut lines = vec![tr.tf(
                "data.imported",
                &[
                    ("path", report.backup.display().to_string()),
                    ("defs", report.imported.defs.to_string()),
                    ("mods", report.imported.mods.to_string()),
                    ("instances", report.imported.instances.to_string()),
                    ("savesets", report.imported.savesets.to_string()),
                ],
            )];
            for warning in &report.warnings {
                lines.push(tr.tf(warning.i18n_key(), &warning.i18n_args()));
            }
            Ok(lines.join("\n"))
        });
    }

    pub(in crate::app) fn draw_data_import_modal(
        &mut self,
        ctx: &egui::Context,
        actions: &mut Vec<Action>,
    ) {
        if self.data_import.is_none() {
            return;
        }
        let title = self.t("data.import.confirm.title");
        let source_label = self.t("data.import.confirm.source");
        let categories_label = self.t("data.import.confirm.categories");
        let note = self.t("data.import.confirm.note");
        let cancel_label = self.t("common.cancel");
        let confirm_label = self.t("data.import.confirm.yes");
        let defs_label = self.t("data.category.defs");
        let mods_label = self.t("data.category.mods");
        let instances_label = self.t("data.category.instances");
        let savesets_label = self.t("data.category.savesets");
        let busy = self.job.is_some();
        let mut outcome = None;

        if let Some(modal) = self.data_import.as_mut() {
            egui::Modal::new(egui::Id::unique("data-import-modal")).show(ctx, |ui| {
                ui.set_max_width(480.0);
                ui.heading(title);
                ui.add_space(4.0);
                ui.label(source_label);
                ui.label(RichText::new(modal.source.display().to_string()).weak());
                ui.add_space(6.0);
                ui.label(categories_label);
                let defs_text = format!("{defs_label} ({})", modal.summary.defs);
                ui.add_enabled(
                    modal.summary.defs > 0,
                    egui::Checkbox::new(&mut modal.selection.defs, defs_text),
                );
                let mods_text = format!("{mods_label} ({})", modal.summary.mods);
                ui.add_enabled(
                    modal.summary.mods > 0,
                    egui::Checkbox::new(&mut modal.selection.mods, mods_text),
                );
                let instances_text = format!("{instances_label} ({})", modal.summary.instances);
                ui.add_enabled(
                    modal.summary.instances > 0,
                    egui::Checkbox::new(&mut modal.selection.instances, instances_text),
                );
                let savesets_text = format!("{savesets_label} ({})", modal.summary.savesets);
                ui.add_enabled(
                    modal.summary.savesets > 0,
                    egui::Checkbox::new(&mut modal.selection.savesets, savesets_text),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(note).weak());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!busy, egui::Button::new(cancel_label))
                        .clicked()
                    {
                        outcome = Some(false);
                    }
                    let can_confirm = modal.selection.any() && !busy;
                    if ui
                        .add_enabled(can_confirm, egui::Button::new(confirm_label))
                        .clicked()
                    {
                        outcome = Some(true);
                    }
                });
            });
        }
        if outcome.is_none() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            outcome = Some(false);
        }
        match outcome {
            Some(false) => self.data_import = None,
            Some(true) => {
                if let Some(modal) = self.data_import.take() {
                    actions.push(Action::RunDataImport {
                        source: modal.source,
                        categories: modal.selection,
                    });
                }
            }
            None => {}
        }
    }
}
