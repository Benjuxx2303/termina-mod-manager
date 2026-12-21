//! Window state and layout. Long operations run in a worker thread so the
//! interface keeps drawing progress while the core works.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use eframe::egui::{self, Color32, RichText};
use fh2mm_core::archive::{self, ImportOptions};
use fh2mm_core::deploy::{self, ActionKind, Conflict, DeployOptions, RestorePlan, Status};
use fh2mm_core::game::{self, GameDefinition};
use fh2mm_core::i18n::{self, Meta, Translator};
use fh2mm_core::instance::{self, Instance, ProfileSwitchSaves};
use fh2mm_core::launch::{self, LaunchMethod};
use fh2mm_core::modpack::{self, ModKind};
use fh2mm_core::profile::{self, Profile};
use fh2mm_core::saveset::{self, BackupInfo, SaveSet};
use fh2mm_core::snapshot::{self, SnapshotInfo};
use fh2mm_core::transfer::{self, DataCategories, DataSummary};
use fh2mm_core::update::{self, Channel, UpdateCheck};
use fh2mm_core::{Error, config, migrate, paths, steam};

mod actions;
mod data;
mod dialogs;
mod instances;
mod jobs;
mod labels;
mod mods;
mod profiles;
mod savesets;
mod theme;
mod ui;
mod updates;
mod widgets;

use jobs::load_row;
pub use theme::install_theme;

/// Maximum number of log lines kept in memory.
const MAX_LOG_LINES: usize = 400;

/// How often a running job asks for a repaint.
const BUSY_REPAINT: Duration = Duration::from_millis(120);

/// Section shown in the main area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Mods,
    Saves,
    Copies,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

struct LogEntry {
    level: Level,
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    Import,
    ActivateProfile,
    Deploy,
    Restore,
    Repair,
    LaunchSteam,
    LaunchExe,
}

enum Msg {
    Progress(String),
    Done(Result<String, String>),
}

struct JobHandle {
    label: String,
    rx: Receiver<Msg>,
}

/// Action that will discard unsaved profile changes once confirmed.
enum DiscardAction {
    LoadSnapshot(String),
    RestoreProfile,
    LoadFile(PathBuf),
}

/// What to do with the saves of a profile being created. Only offered when the
/// instance follows the profile's save set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ProfileSaveSetChoice {
    /// Leave the profile without a save set (the current saves are kept).
    #[default]
    Keep,
    /// Create an empty save set and link it to the new profile.
    New,
    /// Clone the active save set and link the copy to the new profile.
    CloneActive,
    /// Link an existing save set to the new profile.
    Existing,
}

/// Save set work to do after creating a profile.
enum SaveSetPlan {
    Create {
        id: String,
        name: String,
    },
    Clone {
        source: String,
        id: String,
        name: String,
    },
    Link(String),
}

/// A destructive action waiting for the user to confirm it.
enum Confirm {
    Restore {
        plan: RestorePlan,
    },
    RemoveMod {
        id: String,
        name: String,
    },
    DeleteMod {
        id: String,
        name: String,
    },
    DeleteProfile {
        id: String,
        name: String,
    },
    DeleteInstance {
        id: String,
        name: String,
    },
    DeleteSaveSet {
        id: String,
        name: String,
    },
    RestoreSaves {
        id: String,
        name: String,
        backup: String,
    },
    EnableFollowProfile,
    LinkProfileSaveSet {
        save_set: String,
    },
    EditInstance {
        id: String,
        new_id: String,
        old_dir: String,
        new_dir: String,
        steam_app_id: Option<u32>,
    },
    DetachSaves,
    DiscardProfileChanges {
        profile: String,
        action: DiscardAction,
    },
}

struct PendingConfirm {
    what: Confirm,
    /// Text typed by the user; only some actions require it.
    typed: String,
    /// "Don't ask again" checkbox; only shown for some actions.
    dont_ask_again: bool,
    focus_set: bool,
}

impl PendingConfirm {
    fn new(what: Confirm) -> Self {
        Self {
            what,
            typed: String::new(),
            dont_ask_again: false,
            focus_set: false,
        }
    }
}

/// Why a `.fh2profile` file is being picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProfileFileAction {
    /// Apply the file to the selected profile's working state.
    Load,
    /// Create a new profile from the file.
    Import,
}

/// Result of a native file dialog running on its own thread.
enum DialogResult {
    Folder(PathBuf),
    Files(Vec<PathBuf>),
    ProfileOpen {
        path: PathBuf,
        action: ProfileFileAction,
    },
    ProfileSave(PathBuf),
    ModSave {
        id: String,
        path: PathBuf,
    },
    SaveSetSave(PathBuf),
    SaveSetOpen(PathBuf),
    EditFolder(PathBuf),
    DataExport(PathBuf),
    DataImportSource(PathBuf),
}

/// Which save-set form the modal is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum SaveSetFormKind {
    Create,
    Clone,
    Rename,
}

/// State of the create/clone/rename save-set modal.
pub(in crate::app) struct SaveSetForm {
    pub(in crate::app) kind: SaveSetFormKind,
    pub(in crate::app) name: String,
    /// Source set for clone, target id for rename. Empty when creating.
    pub(in crate::app) set_id: String,
    pub(in crate::app) focus_set: bool,
}

/// One row of the active profile's mod list.
struct ModRow {
    id: String,
    name: String,
    kind: ModKind,
    files: usize,
    enabled: bool,
    missing: bool,
    /// Whether the mod belongs to the active profile. Installed mods that are
    /// not in the profile are listed after the profile ones and added when
    /// the user turns them on.
    in_profile: bool,
}

/// Actions collected while drawing, applied afterwards so the UI code never
/// mutates the state it is borrowing.
enum Action {
    Reload,
    ClearLogs,
    ClearError,
    SelectInstance(String),
    SelectProfile(String),
    SetLanguage(String),
    ToggleMod {
        id: String,
        enabled: bool,
    },
    MoveMod {
        id: String,
        position: usize,
    },
    RequestRemoveMod {
        id: String,
        name: String,
    },
    RemoveMod(String),
    RequestDeleteMod {
        id: String,
        name: String,
    },
    DeleteMod(String),
    OpenMod(String),
    ExportMod(String),
    AddMod(String),
    CreateInstance,
    RequestDeleteInstance(String, String),
    DeleteInstance(String),
    DetectSteam,
    DetectSteamGame,
    DetectGameFolder,
    SetDeployBeforeLaunch(bool),
    CreateProfile,
    ShowProfileRename(String),
    RenameProfile,
    CancelProfileRename,
    RequestDeleteProfile(String, String),
    DeleteProfile(String),
    CancelInstanceForm,
    CancelProfileForm,
    SelectSaveSet(String),
    BackupSaveSet,
    RequestRestoreBackup(String),
    RestoreBackup(String),
    RequestFollowProfile,
    AdoptSaves,
    ActivateSaveSet(String),
    ShowSaveSetForm(SaveSetFormKind),
    CreateSaveSet(String),
    CloneSaveSet {
        source: String,
        name: String,
    },
    RenameSaveSet {
        id: String,
        name: String,
    },
    RequestDeleteSaveSet(String),
    ConfirmDeleteSaveSet(String),
    RequestDetachSaves,
    ConfirmDetachSaves,
    RequestRestore,
    BrowseGameDir,
    BrowseModFiles,
    ExportSaveSet,
    BrowseSaveSetImport,
    OpenSaveSet(String),
    SetSwitchMode(ProfileSwitchSaves),
    RequestLinkProfileSaveSet(String),
    LinkProfileSaveSet(String),
    ClearProfileSaveSet,
    SetConfirmSaveSetSwitch(bool),
    SaveSnapshot,
    SelectSnapshot(String),
    RequestLoadSnapshot,
    RequestRestoreProfile,
    ApplyLoadSnapshot(String),
    ApplyRestoreProfile,
    ApplyLoadFile(PathBuf),
    BrowseProfileLoad,
    BrowseProfileExport,
    BrowseProfileImport,
    SetPage(Page),
    ToggleLog,
    SetShowConsole(bool),
    ShowInstanceForm,
    OpenGameDir,
    ShowInstanceEdit,
    CancelInstanceEdit,
    SaveInstanceEdit,
    BrowseInstanceDir,
    ApplyInstanceEdit {
        id: String,
        new_id: String,
        game_dir: String,
        steam_app_id: Option<u32>,
    },
    MoveInstance {
        id: String,
        offset: isize,
    },
    DetectEditSteam,
    CheckUpdates,
    SetCheckUpdates(bool),
    SetUpdateChannel(Channel),
    OpenReleaseUrl(String),
    BrowseDataExport,
    BrowseDataImportZip,
    BrowseDataImportDir,
    RunDataImport {
        source: PathBuf,
        categories: DataCategories,
    },
    ShowProfileForm,
    Start(Box<JobInput>),
}

/// Data needed to start a job.
/// Published update ready to be announced in the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
struct UpdateAvailable {
    version: String,
    release_url: String,
}

/// Data needed to start a job.
struct JobInput {
    job: Job,
    import_path: Option<PathBuf>,
    profile_id: Option<String>,
}

pub struct App {
    data_root: PathBuf,
    translator: Translator,
    language: String,
    languages: Vec<Meta>,
    instances: Vec<Instance>,
    current: Option<Instance>,
    current_game: Option<GameDefinition>,
    instance_id: Option<String>,
    profiles: Vec<Profile>,
    profile_id: String,
    rows: Vec<ModRow>,
    conflicts: Vec<Conflict>,
    conflict_search: String,
    conflict_filter: Option<String>,
    status: Option<Status>,
    logs: Vec<LogEntry>,
    error: Option<String>,
    import_queue: VecDeque<PathBuf>,
    job: Option<JobHandle>,
    pending: Option<PendingConfirm>,
    dialog: Option<Receiver<DialogResult>>,
    show_instance_form: bool,
    new_instance_name: String,
    new_instance_dir: String,
    new_game_id: String,
    new_game_name: String,
    new_game_exe: String,
    new_steam_app_id: String,
    show_instance_edit: bool,
    edit_instance_id: String,
    edit_instance_location: String,
    edit_instance_new_id: String,
    edit_instance_steam_app_id: String,
    draft_game: Option<GameDefinition>,
    deploy_before_launch: bool,
    confirm_save_set_switch: bool,
    show_profile_form: bool,
    new_profile_name: String,
    new_profile_saveset: ProfileSaveSetChoice,
    new_profile_saveset_name: String,
    new_profile_saveset_existing: String,
    show_profile_rename: bool,
    rename_profile_id: String,
    rename_profile_name: String,
    save_sets: Vec<SaveSet>,
    save_set_id: String,
    save_backups: Vec<BackupInfo>,
    saveset_form: Option<SaveSetForm>,
    snapshots: Vec<SnapshotInfo>,
    snapshot_id: String,
    snapshot_name: String,
    dirty: bool,
    page: Page,
    show_log: bool,
    show_console: bool,
    console_owned: bool,
    check_updates: bool,
    update_channel: Channel,
    update_check: Option<Receiver<fh2mm_core::Result<UpdateCheck>>>,
    update_check_manual: bool,
    update_available: Option<UpdateAvailable>,
    update_note: Option<String>,
    data_import: Option<data::DataImportModal>,
}

impl App {
    pub fn new(data_root: PathBuf) -> Self {
        let config = config::load(&data_root).ok();
        let language = config
            .as_ref()
            .and_then(|config| config.language.clone())
            .unwrap_or_else(|| i18n::default_for(&data_root));
        let deploy_before_launch = config
            .as_ref()
            .map(|config| config.deploy_before_launch)
            .unwrap_or(true);
        let show_console = config
            .as_ref()
            .and_then(|config| config.show_console)
            .unwrap_or(cfg!(debug_assertions));
        let confirm_save_set_switch = config
            .as_ref()
            .map(|config| config.confirm_save_set_switch)
            .unwrap_or(true);
        let check_updates = config
            .as_ref()
            .and_then(|config| config.check_updates)
            .unwrap_or(true);
        let update_channel = config
            .as_ref()
            .and_then(|config| config.update_channel)
            .unwrap_or_default();
        let console_state = crate::console::init(show_console);
        let translator = Translator::load(Some(&data_root), &language);
        let languages = i18n::available(&data_root);
        let mut app = Self {
            data_root,
            translator,
            language,
            languages,
            instances: Vec::new(),
            current: None,
            current_game: None,
            instance_id: None,
            profiles: Vec::new(),
            profile_id: String::new(),
            rows: Vec::new(),
            conflicts: Vec::new(),
            conflict_search: String::new(),
            conflict_filter: None,
            status: None,
            logs: Vec::new(),
            error: None,
            import_queue: VecDeque::new(),
            job: None,
            pending: None,
            dialog: None,
            show_instance_form: false,
            new_instance_name: String::new(),
            new_instance_dir: String::new(),
            new_game_id: String::new(),
            new_game_name: String::new(),
            new_game_exe: String::new(),
            new_steam_app_id: String::new(),
            show_instance_edit: false,
            edit_instance_id: String::new(),
            edit_instance_location: String::new(),
            edit_instance_new_id: String::new(),
            edit_instance_steam_app_id: String::new(),
            draft_game: None,
            deploy_before_launch,
            confirm_save_set_switch,
            show_profile_form: false,
            new_profile_name: String::new(),
            new_profile_saveset: ProfileSaveSetChoice::Keep,
            new_profile_saveset_name: String::new(),
            new_profile_saveset_existing: String::new(),
            show_profile_rename: false,
            rename_profile_id: String::new(),
            rename_profile_name: String::new(),
            save_sets: Vec::new(),
            save_set_id: String::new(),
            save_backups: Vec::new(),
            saveset_form: None,
            snapshots: Vec::new(),
            snapshot_id: String::new(),
            snapshot_name: String::new(),
            dirty: false,
            page: Page::Mods,
            show_log: false,
            show_console,
            console_owned: console_state.owned,
            check_updates,
            update_channel,
            update_check: None,
            update_check_manual: false,
            update_available: None,
            update_note: None,
            data_import: None,
        };
        match migrate::run_if_needed(&app.data_root) {
            Ok(Some(report)) => {
                let message = app.tf(
                    "migration.done",
                    &[
                        ("instances", report.instances.len().to_string()),
                        ("sets", report.save_sets.len().to_string()),
                        ("mods", report.mods.to_string()),
                    ],
                );
                app.log(Level::Ok, message);
                for backup in report.backups {
                    let message = app.tf(
                        "migration.backup",
                        &[("path", backup.display().to_string())],
                    );
                    app.log(Level::Info, message);
                }
            }
            Ok(None) => {}
            Err(err) => {
                let message = app.error_text(&err);
                app.fail(message);
            }
        }
        let started = app.t("activity.started");
        app.log(Level::Info, started);
        app.reload();
        if app.check_updates {
            app.start_update_check(false);
        }
        app
    }

    // -----------------------------------------------------------------
    // Language
    // -----------------------------------------------------------------

    fn t(&self, key: &str) -> String {
        self.translator.t(key)
    }

    fn tf(&self, key: &str, args: &[(&str, String)]) -> String {
        self.translator.tf(key, args)
    }

    fn error_text(&self, error: &Error) -> String {
        self.translator.error_message(error)
    }

    fn set_language(&mut self, code: String) {
        let translator = Translator::load(Some(&self.data_root), &code);
        let name = translator.meta().name.clone();
        self.translator = translator;
        self.language = code.clone();
        if let Err(err) = config::set_language(&self.data_root, &code) {
            let message = self.error_text(&err);
            self.fail(message);
        }
        let message = self.tf("settings.language.changed", &[("name", name)]);
        self.log(Level::Ok, message);
    }

    fn set_show_console(&mut self, show: bool) {
        if let Err(err) = config::set_show_console(&self.data_root, show) {
            let message = self.error_text(&err);
            self.fail(message);
            return;
        }
        self.show_console = show;
        crate::console::set_visible(show);
        let key = if show {
            "settings.console.changed_on"
        } else {
            "settings.console.changed_off"
        };
        let message = self.t(key);
        self.log(Level::Ok, message);
    }

    // -----------------------------------------------------------------
    // State
    // -----------------------------------------------------------------

    fn log(&mut self, level: Level, text: impl Into<String>) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.drain(0..MAX_LOG_LINES / 4);
        }
        self.logs.push(LogEntry {
            level,
            text: text.into(),
        });
    }

    fn fail(&mut self, message: String) {
        self.log(Level::Error, message.clone());
        self.error = Some(message);
    }

    /// Reloads the mod list and conflicts without hashing every deployed file.
    fn reload_profile(&mut self) {
        self.reload_inner(false);
    }

    fn reload(&mut self) {
        self.reload_inner(true);
    }

    fn reload_inner(&mut self, full_status: bool) {
        self.languages = i18n::available(&self.data_root);

        match instance::list(&self.data_root) {
            Ok(list) => self.instances = list,
            Err(err) => {
                self.instances.clear();
                let message = self.tf("instance.list_failed", &[("error", self.error_text(&err))]);
                self.fail(message);
            }
        }

        let config = config::load(&self.data_root).ok();
        if let Some(config) = &config {
            instance::sort_by_order(&mut self.instances, &config.instance_order);
        }
        let previous_instance = self.instance_id.clone();
        let chosen = self
            .instance_id
            .clone()
            .filter(|id| self.instances.iter().any(|item| &item.id == id))
            .or_else(|| {
                config
                    .and_then(|config| config.active_instance)
                    .filter(|id| self.instances.iter().any(|item| &item.id == id))
            })
            .or_else(|| self.instances.first().map(|item| item.id.clone()));

        if previous_instance != chosen {
            self.conflict_search.clear();
            self.conflict_filter = None;
        }
        self.instance_id = chosen;

        let Some(instance_id) = self.instance_id.clone() else {
            self.clear_selected();
            return;
        };

        let instance = match instance::load(&self.data_root, &instance_id) {
            Ok(instance) => instance,
            Err(err) => {
                self.clear_selected();
                let message = self.tf(
                    "instance.load_failed",
                    &[("id", instance_id), ("error", self.error_text(&err))],
                );
                self.fail(message);
                return;
            }
        };

        self.current_game = match game::load(&self.data_root, &instance.game) {
            Ok(definition) => Some(definition),
            Err(err) => {
                let message = self.tf(
                    "game.load_failed",
                    &[
                        ("id", instance.game.clone()),
                        ("error", self.error_text(&err)),
                    ],
                );
                self.log(Level::Warn, message);
                None
            }
        };

        self.profiles = match profile::list(&self.data_root, &instance_id) {
            Ok(profiles) => profiles,
            Err(err) => {
                let message = self.tf("profile.list_failed", &[("error", self.error_text(&err))]);
                self.log(Level::Warn, message);
                Vec::new()
            }
        };

        self.profile_id = if self
            .profiles
            .iter()
            .any(|item| item.id == instance.active_profile)
        {
            instance.active_profile.clone()
        } else {
            self.profiles
                .first()
                .map(|item| item.id.clone())
                .unwrap_or_default()
        };

        self.save_sets = match saveset::list(&self.data_root, &instance_id) {
            Ok(sets) => sets,
            Err(err) => {
                let message = self.tf("saveset.list_failed", &[("error", self.error_text(&err))]);
                self.log(Level::Warn, message);
                Vec::new()
            }
        };
        self.save_set_id = savesets::choose_save_set_id(
            &self.save_set_id,
            instance.active_save_set.as_deref(),
            &self.save_sets,
        );
        if let Some(form) = &self.saveset_form
            && !form.set_id.is_empty()
            && !self.save_sets.iter().any(|set| set.id == form.set_id)
        {
            self.saveset_form = None;
        }
        self.reload_save_backups();

        let library_dir = paths::game_library_dir(&self.data_root, &instance.game);
        self.rows.clear();

        if !self.profile_id.is_empty() {
            match snapshot::state(&self.data_root, &instance_id, &self.profile_id) {
                Ok(state) => {
                    self.snapshots = state.snapshots;
                    self.dirty = state.dirty;
                }
                Err(err) => {
                    self.snapshots.clear();
                    self.dirty = false;
                    let message = self.tf(
                        "profile.snapshot.list_failed",
                        &[("error", self.error_text(&err))],
                    );
                    self.log(Level::Warn, message);
                }
            }
            self.snapshot_id = if self
                .snapshots
                .iter()
                .any(|info| info.id == self.snapshot_id)
            {
                self.snapshot_id.clone()
            } else {
                self.snapshots
                    .last()
                    .map(|info| info.id.clone())
                    .unwrap_or_default()
            };

            let mut profile_ids: Vec<String> = Vec::new();
            match profile::load(&self.data_root, &instance_id, &self.profile_id) {
                Ok(profile) => {
                    profile_ids = profile.mods.iter().map(|entry| entry.id.clone()).collect();
                    for entry in &profile.mods {
                        self.rows.push(load_row(
                            &library_dir,
                            &entry.id,
                            entry.enabled,
                            true,
                            &self.translator,
                        ));
                    }
                }
                Err(err) => {
                    let message = self.tf(
                        "profile.load_failed",
                        &[
                            ("id", self.profile_id.clone()),
                            ("error", self.error_text(&err)),
                        ],
                    );
                    self.log(Level::Warn, message);
                }
            }

            // Installed mods that are not in the profile are listed after the
            // profile ones so every mod is visible at once.
            match modpack::list(&library_dir) {
                Ok(installed) => {
                    for item in installed {
                        if !profile_ids.contains(&item.id) {
                            self.rows.push(load_row(
                                &library_dir,
                                &item.id,
                                false,
                                false,
                                &self.translator,
                            ));
                        }
                    }
                }
                Err(err) => {
                    let message =
                        self.tf("activity.mods_failed", &[("error", self.error_text(&err))]);
                    self.log(Level::Warn, message);
                }
            }

            self.conflicts = match deploy::conflicts(&self.data_root, &instance_id) {
                Ok(conflicts) => conflicts,
                Err(err) => {
                    let message = self.tf(
                        "activity.conflicts_failed",
                        &[("error", self.error_text(&err))],
                    );
                    self.log(Level::Warn, message);
                    Vec::new()
                }
            };

            if full_status {
                self.status = match deploy::status(&self.data_root, &instance_id) {
                    Ok(status) => Some(status),
                    Err(err) => {
                        let message = self.tf(
                            "activity.status_failed",
                            &[("error", self.error_text(&err))],
                        );
                        self.log(Level::Warn, message);
                        None
                    }
                };
            }
        } else {
            self.conflicts.clear();
            self.status = None;
            self.snapshots.clear();
            self.snapshot_id.clear();
            self.dirty = false;
        }

        self.current = Some(instance);
    }

    fn clear_selected(&mut self) {
        self.current = None;
        self.current_game = None;
        self.profiles.clear();
        self.profile_id.clear();
        self.rows.clear();
        self.conflicts.clear();
        self.conflict_search.clear();
        self.conflict_filter = None;
        self.status = None;
        self.save_sets.clear();
        self.save_set_id.clear();
        self.save_backups.clear();
        self.saveset_form = None;
        self.snapshots.clear();
        self.snapshot_id.clear();
        self.dirty = false;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_job(&ctx);
        self.poll_dialog(&ctx);
        self.poll_update_check(&ctx);
        self.handle_dropped_files(&ctx);

        let hovering = ctx.input(|input| !input.raw.hovered_files.is_empty());
        let mut actions = Vec::new();

        egui::Panel::top("cabecera").show(ui, |ui| {
            self.draw_header(ui, &mut actions);
        });

        if self.show_log {
            egui::Panel::bottom("registro")
                .resizable(true)
                .default_size(180.0)
                .show(ui, |ui| {
                    self.draw_log_panel(ui, &mut actions);
                });
        }

        egui::Panel::left("navegacion")
            .resizable(false)
            .default_size(168.0)
            .show(ui, |ui| {
                self.draw_sidebar(ui, &mut actions);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("contenido")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(8.0);
                    self.draw_error_banner(ui, &mut actions);

                    let show_instance_form = self.show_instance_form || self.instances.is_empty();
                    if show_instance_form {
                        self.draw_instance_form(ui, &mut actions, !self.instances.is_empty());
                        ui.separator();
                    }

                    if self.show_instance_edit {
                        self.draw_instance_edit_form(ui, &mut actions);
                        ui.separator();
                    }

                    if self.instance_id.is_none() {
                        let text = self.t("instance.none_registered");
                        ui.label(text);
                        ui.separator();
                        self.draw_settings(ui, &mut actions);
                        return;
                    }

                    if self.show_profile_form {
                        self.draw_profile_form(ui, &mut actions);
                        ui.separator();
                    }

                    if self.show_profile_rename {
                        self.draw_profile_rename_form(ui, &mut actions);
                        ui.separator();
                    }

                    match self.page {
                        Page::Mods => self.draw_mods_page(ui, &mut actions, hovering),
                        Page::Saves => self.draw_saveset_section(ui, &mut actions),
                        Page::Copies => self.draw_snapshot_section(ui, &mut actions),
                        Page::Settings => self.draw_settings(ui, &mut actions),
                    }
                    ui.add_space(12.0);
                });
        });

        if let Some(confirmed) = self.draw_confirm(&ctx) {
            if confirmed && self.job.is_some() {
                // Keep the confirmation open so the user can retry once the
                // running job ends.
                let message = self.t("activity.busy");
                self.fail(message);
            } else if let Some(pending) = self.pending.take()
                && confirmed
            {
                let dont_ask_again = pending.dont_ask_again;
                match pending.what {
                    Confirm::Restore { .. } => actions.push(Action::Start(Box::new(JobInput {
                        job: Job::Restore,
                        import_path: None,
                        profile_id: None,
                    }))),
                    Confirm::RemoveMod { id, .. } => actions.push(Action::RemoveMod(id)),
                    Confirm::DeleteMod { id, .. } => actions.push(Action::DeleteMod(id)),
                    Confirm::DeleteProfile { id, .. } => actions.push(Action::DeleteProfile(id)),
                    Confirm::DeleteInstance { id, .. } => actions.push(Action::DeleteInstance(id)),
                    Confirm::DeleteSaveSet { id, .. } => {
                        actions.push(Action::ConfirmDeleteSaveSet(id))
                    }
                    Confirm::RestoreSaves { backup, .. } => {
                        actions.push(Action::RestoreBackup(backup))
                    }
                    Confirm::EnableFollowProfile => {
                        actions.push(Action::SetSwitchMode(ProfileSwitchSaves::FollowProfile))
                    }
                    Confirm::LinkProfileSaveSet { save_set } => {
                        if dont_ask_again {
                            actions.push(Action::SetConfirmSaveSetSwitch(false));
                        }
                        actions.push(Action::LinkProfileSaveSet(save_set));
                    }
                    Confirm::DetachSaves => actions.push(Action::ConfirmDetachSaves),
                    Confirm::DiscardProfileChanges { action, .. } => actions.push(match action {
                        DiscardAction::LoadSnapshot(id) => Action::ApplyLoadSnapshot(id),
                        DiscardAction::RestoreProfile => Action::ApplyRestoreProfile,
                        DiscardAction::LoadFile(path) => Action::ApplyLoadFile(path),
                    }),
                    Confirm::EditInstance {
                        id,
                        new_id,
                        new_dir,
                        steam_app_id,
                        ..
                    } => actions.push(Action::ApplyInstanceEdit {
                        id,
                        new_id,
                        game_dir: new_dir,
                        steam_app_id,
                    }),
                }
            }
        }

        self.draw_saveset_form(&ctx, &mut actions);
        self.draw_data_import_modal(&ctx, &mut actions);

        for action in actions {
            self.apply(action);
        }

        self.start_next_import();
    }
}
