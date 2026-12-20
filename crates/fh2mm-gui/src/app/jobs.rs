use super::dialogs::file_name;
use super::labels::files_label;
use super::*;

// Background jobs and the data rows derived from the library.

impl App {
    pub(in crate::app) fn start_job(&mut self, input: JobInput) {
        if self.job.is_some() {
            let message = self.t("activity.busy");
            self.fail(message);
            return;
        }
        let Some(instance_id) = self.instance_id.clone() else {
            let message = self.t("activity.select_instance");
            self.fail(message);
            return;
        };

        let data_root = self.data_root.clone();
        let label = job_label(&self.translator, &input);
        let (tx, rx) = mpsc::channel();
        self.job = Some(JobHandle {
            label: label.clone(),
            rx,
        });
        self.error = None;
        let started = self.tf("activity.started_job", &[("label", label)]);
        self.log(Level::Info, started);

        let translator = self.translator.clone();
        std::thread::spawn(move || {
            let result = run_job(&data_root, &instance_id, &input, &tx, &translator);
            let _ = tx.send(Msg::Done(result));
        });
    }

    pub(in crate::app) fn start_activate_profile(&mut self, profile_id: String) {
        self.start_job(JobInput {
            job: Job::ActivateProfile,
            import_path: None,
            profile_id: Some(profile_id),
        });
    }

    pub(in crate::app) fn poll_job(&mut self, ctx: &egui::Context) {
        let (progressed, finished, disconnected) = {
            let Some(handle) = self.job.as_ref() else {
                return;
            };
            let mut progressed = Vec::new();
            let mut finished = None;
            let mut disconnected = false;
            loop {
                match handle.rx.try_recv() {
                    Ok(Msg::Progress(text)) => progressed.push(text),
                    Ok(Msg::Done(result)) => {
                        finished = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            (progressed, finished, disconnected)
        };

        for text in progressed {
            self.log(Level::Info, text);
        }

        if let Some(result) = finished {
            self.job = None;
            match result {
                Ok(text) => {
                    self.error = None;
                    self.log(Level::Ok, text);
                }
                Err(text) => self.fail(text),
            }
            self.reload();
            self.start_next_import();
        } else if disconnected {
            self.job = None;
            let message = self.t("activity.unexpected_end");
            self.fail(message);
            self.reload();
            self.start_next_import();
        } else {
            ctx.request_repaint_after(BUSY_REPAINT);
        }
    }

    pub(in crate::app) fn queue_import(&mut self, path: PathBuf) {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase());
        if !matches!(extension.as_deref(), Some("zip") | Some("7z") | Some("rar")) {
            let message = self.tf("mod.import.bad_extension", &[("file", file_name(&path))]);
            self.fail(message);
            return;
        }
        if self.instance_id.is_none() {
            let message = self.t("mod.import.need_instance");
            self.fail(message);
            return;
        }
        let message = self.tf("mod.import.queued_one", &[("file", file_name(&path))]);
        self.log(Level::Info, message);
        self.import_queue.push_back(path);
        self.start_next_import();
    }

    pub(in crate::app) fn start_next_import(&mut self) {
        let modal_open =
            self.pending.is_some() || self.saveset_form.is_some() || self.dialog.is_some();
        if !import_can_start(self.job.is_some(), self.instance_id.is_some(), modal_open) {
            return;
        }
        let Some(path) = self.import_queue.pop_front() else {
            return;
        };
        self.start_job(JobInput {
            job: Job::Import,
            import_path: Some(path),
            profile_id: None,
        });
    }

    pub(in crate::app) fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        for path in dropped {
            self.queue_import(path);
        }
    }
}

pub(in crate::app) fn run_job(
    data_root: &Path,
    instance_id: &str,
    input: &JobInput,
    tx: &Sender<Msg>,
    tr: &Translator,
) -> Result<String, String> {
    let progress = |text: String| {
        let _ = tx.send(Msg::Progress(text));
    };

    match input.job {
        Job::Import => {
            let Some(path) = &input.import_path else {
                return Err(tr.t("mod.import.missing_path"));
            };
            progress(tr.tf("mod.import.progress", &[("file", file_name(path))]));
            let report = archive::import(data_root, instance_id, path, &ImportOptions::default())
                .map_err(|err| tr.error_message(&err))?;

            let root = if report.root.is_empty() {
                tr.t("mod.import.no_root")
            } else {
                tr.tf("mod.import.root", &[("root", report.root.clone())])
            };
            let mut text = tr.tf(
                "mod.import.done",
                &[
                    ("id", report.installed.id.clone()),
                    ("files", files_label(tr, report.installed.files.len())),
                    ("root", root),
                ],
            );
            if !report.installed.ignored_files.is_empty() {
                text.push_str(&format!(
                    " {}",
                    tr.tf(
                        "mod.import.ignored",
                        &[("files", report.installed.ignored_files.join(", "))],
                    )
                ));
            }
            let added = instance::load(data_root, instance_id).and_then(|instance| {
                profile::add_mod(
                    data_root,
                    instance_id,
                    &instance.active_profile,
                    &report.installed.id,
                )
            });
            text.push(' ');
            match added {
                Ok(_) => text.push_str(&tr.t("mod.import.added")),
                Err(err) => text.push_str(&tr.tf(
                    "mod.import.add_failed",
                    &[("error", tr.error_message(&err))],
                )),
            }
            Ok(text)
        }
        Job::ActivateProfile => {
            let Some(profile_id) = &input.profile_id else {
                return Err(tr.t("profile.activate.missing"));
            };
            progress(tr.tf("profile.activate.progress", &[("id", profile_id.clone())]));
            let report = profile::activate(data_root, instance_id, profile_id)
                .map_err(|err| tr.error_message(&err))?;
            let mut text = tr.tf("profile.active", &[("id", profile_id.clone())]);
            match report.save_set {
                Some(switched) => {
                    text.push_str(&format!(
                        " {}",
                        tr.tf("profile.activate.saves", &[("id", switched.save_set)])
                    ));
                    if let Some(backup) = switched.backup {
                        text.push_str(&format!(
                            " {}",
                            tr.tf(
                                "profile.activate.backup",
                                &[("path", backup.display().to_string())],
                            )
                        ));
                    }
                }
                None => text.push_str(&format!(" {}", tr.t("profile.activate.keeps_saves"))),
            }
            Ok(text)
        }
        Job::Deploy => {
            progress(tr.t("deploy.progress"));
            let report = deploy::deploy(data_root, instance_id, &DeployOptions { dry_run: false })
                .map_err(|err| tr.error_message(&err))?;

            let mut lines = Vec::new();
            if report.actions.is_empty() {
                lines.push(tr.t("deploy.no_changes_short"));
            } else {
                lines.push(tr.tf(
                    "deploy.done",
                    &[("count", report.actions.len().to_string())],
                ));
                for action in &report.actions {
                    let symbol = match action.kind {
                        ActionKind::Add => "+",
                        ActionKind::Update => "~",
                        ActionKind::Remove => "-",
                    };
                    lines.push(tr.tf(
                        "deploy.action.line_short",
                        &[
                            ("symbol", symbol.to_string()),
                            ("path", action.path.clone()),
                            ("mod", action.mod_id.clone()),
                        ],
                    ));
                }
            }
            for warning in &report.warnings {
                lines.push(tr.tf(warning.i18n_key(), &warning.i18n_args()));
            }
            for conflict in &report.conflicts {
                lines.push(tr.tf(
                    "deploy.conflict",
                    &[
                        ("path", conflict.path.clone()),
                        ("winner", conflict.winner.clone()),
                        ("losers", conflict.losers.join(", ")),
                    ],
                ));
            }
            Ok(lines.join("\n"))
        }
        Job::Restore => {
            progress(tr.t("restore.progress"));
            let report =
                deploy::restore(data_root, instance_id).map_err(|err| tr.error_message(&err))?;
            let mut lines = vec![tr.tf(
                "restore.done",
                &[
                    ("removed", report.removed.len().to_string()),
                    ("restored", report.restored.len().to_string()),
                ],
            )];
            for warning in &report.warnings {
                lines.push(tr.tf(warning.i18n_key(), &warning.i18n_args()));
            }
            Ok(lines.join("\n"))
        }
        Job::Repair => {
            progress(tr.t("repair.progress"));
            let report =
                deploy::repair(data_root, instance_id).map_err(|err| tr.error_message(&err))?;
            let mut lines = if report.had_pending {
                vec![tr.tf(
                    "repair.done",
                    &[
                        ("removed", report.removed.len().to_string()),
                        ("restored", report.restored.len().to_string()),
                    ],
                )]
            } else {
                vec![tr.t("repair.nothing_short")]
            };
            for warning in &report.warnings {
                lines.push(tr.tf(warning.i18n_key(), &warning.i18n_args()));
            }
            Ok(lines.join("\n"))
        }
        Job::LaunchSteam | Job::LaunchExe => {
            let method = if matches!(input.job, Job::LaunchSteam) {
                LaunchMethod::Steam
            } else {
                LaunchMethod::Exe
            };
            progress(tr.t(match method {
                LaunchMethod::Steam => "launch.progress",
                LaunchMethod::Exe => "launch.progress_exe",
            }));
            let report = launch::launch(data_root, instance_id, method)
                .map_err(|err| tr.error_message(&err))?;
            let instance =
                instance::load(data_root, instance_id).map_err(|err| tr.error_message(&err))?;
            let mut lines = Vec::new();
            if report.deployed {
                lines.push(tr.tf(
                    "launch.deployed",
                    &[("profile", instance.active_profile.clone())],
                ));
            }
            match method {
                LaunchMethod::Steam => lines.push(tr.tf(
                    "launch.done_short",
                    &[
                        ("name", instance.name),
                        ("url", report.url.unwrap_or_default()),
                    ],
                )),
                LaunchMethod::Exe => lines.push(
                    tr.tf(
                        "launch.done_exe",
                        &[
                            ("name", instance.name),
                            (
                                "exe",
                                report
                                    .exe
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_default(),
                            ),
                        ],
                    ),
                ),
            }
            Ok(lines.join("\n"))
        }
    }
}

pub(in crate::app) fn load_row(
    library_dir: &Path,
    mod_id: &str,
    enabled: bool,
    in_profile: bool,
    tr: &Translator,
) -> ModRow {
    match modpack::load(library_dir, mod_id) {
        Ok(installed) => ModRow {
            id: installed.id,
            name: installed.name,
            kind: installed.kind,
            files: installed.files.len(),
            enabled,
            missing: false,
            in_profile,
        },
        Err(Error::NotFound { .. }) => ModRow {
            id: mod_id.to_string(),
            name: tr.t("profile.mods.not_installed"),
            kind: ModKind::Unknown,
            files: 0,
            enabled,
            missing: true,
            in_profile,
        },
        Err(_) => ModRow {
            id: mod_id.to_string(),
            name: tr.t("profile.mods.read_error"),
            kind: ModKind::Unknown,
            files: 0,
            enabled,
            missing: true,
            in_profile,
        },
    }
}

pub(in crate::app) fn job_label(tr: &Translator, input: &JobInput) -> String {
    match input.job {
        Job::Import => input
            .import_path
            .as_ref()
            .map(|path| tr.tf("job.import", &[("file", file_name(path))]))
            .unwrap_or_else(|| tr.t("job.import_generic")),
        Job::ActivateProfile => input
            .profile_id
            .as_ref()
            .map(|id| tr.tf("job.activate", &[("id", id.clone())]))
            .unwrap_or_else(|| tr.t("job.activate_generic")),
        Job::Deploy => tr.t("job.deploy"),
        Job::Restore => tr.t("job.restore"),
        Job::Repair => tr.t("job.repair"),
        Job::LaunchSteam => tr.t("job.launch"),
        Job::LaunchExe => tr.t("job.launch_exe"),
    }
}

/// Whether a queued import may start now: no job running, an instance
/// selected and no modal or native dialog open that could mutate the same
/// state while the worker runs.
pub(in crate::app) fn import_can_start(
    has_job: bool,
    has_instance: bool,
    modal_open: bool,
) -> bool {
    !has_job && has_instance && !modal_open
}

#[cfg(test)]
mod tests {
    use super::import_can_start;

    #[test]
    fn imports_wait_for_the_job_and_open_dialogs() {
        assert!(import_can_start(false, true, false));
        assert!(!import_can_start(true, true, false));
        assert!(!import_can_start(false, false, false));
        assert!(!import_can_start(false, true, true));
    }
}
