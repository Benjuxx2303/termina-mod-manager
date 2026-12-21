//! Error type shared by every core module.
//!
//! Error variants carry their data as fields; user-facing text lives in the
//! language catalogs and is resolved by the CLI or GUI through
//! [`Error::i18n_key`], [`Error::i18n_args`] and [`Error::entity_kind`].
//! The `Display` implementation is English because it is only used in logs.

use std::path::PathBuf;

use thiserror::Error;

/// Entity named by [`Error::AlreadyExists`] and [`Error::NotFound`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Instance,
    Profile,
    Mod,
    ProfileMod,
    File,
    SaveSet,
    Snapshot,
    Game,
}

impl EntityKind {
    /// Catalog key describing the entity in the active language.
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Instance => "common.kind.instance",
            Self::Profile => "common.kind.profile",
            Self::Mod => "common.kind.mod",
            Self::ProfileMod => "common.kind.profile_mod",
            Self::File => "common.kind.file",
            Self::SaveSet => "common.kind.save_set",
            Self::Snapshot => "common.kind.snapshot",
            Self::Game => "common.kind.game",
        }
    }
}

/// Invalid operation with a translatable description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationError {
    PluginEntryWithoutName { origin: String },
    PluginsListMissing { origin: String },
    PluginsListParse { origin: String, message: String },
    PluginsListWrite { message: String },
    NoGameFiles,
    DuplicatePaths { path: String },
    NoFreeDownloadName,
    NoTempImportDir,
    IgnoredFileNotSaved,
    WriteIsRemoval,
    DirectoryWhereFileExpected { path: String },
    DeploymentMethodMissing { path: String },
    PreviousStateMissing { path: String },
    SameProfile,
    PositionOutOfRange { max: usize },
    SameSaveSet,
    UnexpectedSaveLink { path: String, target: String },
    DirectLaunchUnsupported,
    NoFreeNameWhileCopying,
    GameFileHardlinked { path: String },
    GameFilesAlreadyModded { path: String },
    MultiVolumeRar,
    InvalidSwitchState,
    InstanceDeployed,
    SwitchInProgress,
    NoDataSelected,
}

impl OperationError {
    /// Catalog key for this operation error.
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::PluginEntryWithoutName { .. } => "error.plugin_entry_without_name",
            Self::PluginsListMissing { .. } => "error.plugins_list_missing",
            Self::PluginsListParse { .. } => "error.plugins_list_parse",
            Self::PluginsListWrite { .. } => "error.plugins_list_write",
            Self::NoGameFiles => "error.no_game_files",
            Self::DuplicatePaths { .. } => "error.duplicate_paths",
            Self::NoFreeDownloadName => "error.no_free_download_name",
            Self::NoTempImportDir => "error.no_temp_import_dir",
            Self::IgnoredFileNotSaved => "error.ignored_file_not_saved",
            Self::WriteIsRemoval => "error.write_is_removal",
            Self::DirectoryWhereFileExpected { .. } => "error.directory_where_file_expected",
            Self::DeploymentMethodMissing { .. } => "error.deployment_method_missing",
            Self::PreviousStateMissing { .. } => "error.previous_state_missing",
            Self::SameProfile => "error.same_profile",
            Self::PositionOutOfRange { .. } => "error.position_out_of_range",
            Self::SameSaveSet => "error.same_save_set",
            Self::UnexpectedSaveLink { .. } => "error.unexpected_save_link",
            Self::DirectLaunchUnsupported => "error.exe_launch_unsupported",
            Self::NoFreeNameWhileCopying => "error.no_free_name",
            Self::GameFileHardlinked { .. } => "error.game_file_hardlinked",
            Self::GameFilesAlreadyModded { .. } => "error.game_files_already_modded",
            Self::MultiVolumeRar => "error.multi_volume_rar",
            Self::InvalidSwitchState => "error.invalid_switch_state",
            Self::InstanceDeployed => "error.instance_deployed",
            Self::SwitchInProgress => "error.switch_in_progress",
            Self::NoDataSelected => "error.no_data_selected",
        }
    }

    /// Values for the placeholders of [`OperationError::i18n_key`].
    pub fn i18n_args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::PluginEntryWithoutName { origin } | Self::PluginsListMissing { origin } => {
                vec![("origin", origin.clone())]
            }
            Self::PluginsListParse { origin, message } => {
                vec![("origin", origin.clone()), ("message", message.clone())]
            }
            Self::PluginsListWrite { message } => vec![("message", message.clone())],
            Self::NoGameFiles
            | Self::NoFreeDownloadName
            | Self::NoTempImportDir
            | Self::IgnoredFileNotSaved
            | Self::WriteIsRemoval
            | Self::SameProfile
            | Self::SameSaveSet
            | Self::DirectLaunchUnsupported
            | Self::NoFreeNameWhileCopying
            | Self::MultiVolumeRar
            | Self::InvalidSwitchState
            | Self::InstanceDeployed
            | Self::SwitchInProgress
            | Self::NoDataSelected => Vec::new(),
            Self::DuplicatePaths { path }
            | Self::DirectoryWhereFileExpected { path }
            | Self::DeploymentMethodMissing { path }
            | Self::PreviousStateMissing { path }
            | Self::GameFileHardlinked { path }
            | Self::GameFilesAlreadyModded { path } => vec![("path", path.clone())],
            Self::PositionOutOfRange { max } => vec![("max", max.to_string())],
            Self::UnexpectedSaveLink { path, target } => {
                vec![("path", path.clone()), ("target", target.clone())]
            }
        }
    }
}

impl std::fmt::Display for OperationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PluginEntryWithoutName { origin } => {
                write!(f, "a plugin entry without a name was found in «{origin}»")
            }
            Self::PluginsListMissing { origin } => {
                write!(f, "«{origin}» does not contain a $plugins list")
            }
            Self::PluginsListParse { origin, message } => {
                write!(
                    f,
                    "could not parse the $plugins list of «{origin}»: {message}"
                )
            }
            Self::PluginsListWrite { message } => {
                write!(f, "could not write the $plugins list: {message}")
            }
            Self::NoGameFiles => write!(f, "the archive contains no files for the game"),
            Self::DuplicatePaths { path } => write!(
                f,
                "the archive contains duplicate paths or paths differing only in case: «{path}»"
            ),
            Self::NoFreeDownloadName => write!(f, "no free name was found in downloads/"),
            Self::NoTempImportDir => write!(f, "could not create a temporary import folder"),
            Self::IgnoredFileNotSaved => write!(f, "could not save an ignored file under extra/"),
            Self::WriteIsRemoval => write!(f, "a write action cannot also be a removal"),
            Self::DirectoryWhereFileExpected { path } => {
                write!(f, "a folder exists where the file {path} should go")
            }
            Self::DeploymentMethodMissing { path } => {
                write!(f, "the deployment method of «{path}» was not recorded")
            }
            Self::PreviousStateMissing { path } => {
                write!(f, "the previous state of «{path}» is missing")
            }
            Self::SameProfile => write!(f, "the target profile must differ from the source"),
            Self::PositionOutOfRange { max } => {
                write!(f, "the position must be between 1 and {max}")
            }
            Self::SameSaveSet => write!(f, "the target save set must differ from the source"),
            Self::UnexpectedSaveLink { path, target } => write!(
                f,
                "{path} is a link to {target}, outside this instance's save sets"
            ),
            Self::DirectLaunchUnsupported => write!(
                f,
                "the game executable cannot be started directly on this platform; use Steam"
            ),
            Self::NoFreeNameWhileCopying => {
                write!(f, "no free name was found while copying downloads")
            }
            Self::GameFileHardlinked { path } => write!(
                f,
                "the game file «{path}» is hardlinked to another file, probably deployed by another instance"
            ),
            Self::GameFilesAlreadyModded { path } => write!(
                f,
                "the game folder already matches the active profile's mods (for example, «{path}»)"
            ),
            Self::MultiVolumeRar => {
                write!(f, "multi-volume RAR archives are not supported")
            }
            Self::InvalidSwitchState => {
                write!(f, "the saved switch state is corrupted or incomplete")
            }
            Self::InstanceDeployed => write!(
                f,
                "the instance still has a deployment; restore the original files first"
            ),
            Self::SwitchInProgress => write!(
                f,
                "a save-set switch is pending; finish the save operation first"
            ),
            Self::NoDataSelected => write!(f, "no data category was selected"),
        }
    }
}

/// Context of an archive read failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveContext {
    InvalidZip,
    ReadEntry,
    InvalidEntryName,
    InvalidSevenZ,
    ExtractSevenZ,
    InvalidRar,
    ExtractRar,
    EncryptedRar,
}

impl ArchiveContext {
    /// Catalog key for this archive context.
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::InvalidZip => "error.archive_invalid_zip",
            Self::ReadEntry => "error.archive_read_entry",
            Self::InvalidEntryName => "error.archive_invalid_entry_name",
            Self::InvalidSevenZ => "error.archive_invalid_7z",
            Self::ExtractSevenZ => "error.archive_extract_7z",
            Self::InvalidRar => "error.archive_invalid_rar",
            Self::ExtractRar => "error.archive_extract_rar",
            Self::EncryptedRar => "error.archive_encrypted_rar",
        }
    }
}

/// Invalid game definition with a translatable description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameDefinitionError {
    WrongId {
        file: String,
        found: String,
        expected: String,
    },
    EmptyField {
        field: &'static str,
    },
    UnsafeRelative {
        field: &'static str,
        value: String,
    },
}

impl GameDefinitionError {
    /// Catalog key for this definition error.
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::WrongId { .. } => "error.game_wrong_id",
            Self::EmptyField { .. } => "error.game_empty_field",
            Self::UnsafeRelative { .. } => "error.game_unsafe_relative",
        }
    }

    /// Values for the placeholders of [`GameDefinitionError::i18n_key`].
    pub fn i18n_args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::WrongId {
                file,
                found,
                expected,
            } => vec![
                ("file", file.clone()),
                ("found", found.clone()),
                ("expected", expected.clone()),
            ],
            Self::EmptyField { field } => vec![("field", field.to_string())],
            Self::UnsafeRelative { field, value } => {
                vec![("field", field.to_string()), ("value", value.clone())]
            }
        }
    }
}

impl std::fmt::Display for GameDefinitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongId {
                file,
                found,
                expected,
            } => write!(
                f,
                "the file {file} defines the game «{found}» instead of «{expected}»"
            ),
            Self::EmptyField { field } => write!(f, "{field} is empty"),
            Self::UnsafeRelative { field, value } => {
                write!(f, "{field} «{value}» is not a safe relative path")
            }
        }
    }
}

/// Errors returned by `fh2mm-core`.
#[derive(Debug, Error)]
pub enum Error {
    #[error(
        "no user data directory was found; set APPDATA on Windows or XDG_DATA_HOME/HOME on Unix"
    )]
    MissingDataDir,

    #[error("could not determine the executable path: {0}")]
    CurrentExe(String),

    #[error("the executable path has no containing directory: {}", .0.display())]
    InvalidExePath(PathBuf),

    #[error("invalid path: {}", .0.display())]
    InvalidPath(PathBuf),

    #[error("could not access {}: {source}", .path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("invalid identifier «{0}»; use lowercase letters, digits and hyphens")]
    InvalidId(String),

    #[error("name «{0}» cannot produce a valid identifier")]
    InvalidName(String),

    #[error("{kind:?} with identifier «{id}» already exists")]
    AlreadyExists { kind: EntityKind, id: String },

    #[error("{kind:?} with identifier «{id}» does not exist")]
    NotFound { kind: EntityKind, id: String },

    #[error("the game folder does not exist or is not a directory: {}", .0.display())]
    InvalidGameDir(PathBuf),

    #[error("instance «{existing}» already uses that game folder")]
    DuplicateGameDir { existing: String },

    #[error("the active profile «{0}» cannot be deleted")]
    ActiveProfile(String),

    #[error("the active save set «{0}» cannot be deleted")]
    ActiveSaveSet(String),

    #[error("the instance does not manage its saves yet; adopt them into a save set first")]
    SavesNotAdopted,

    #[error("could not open {}: {message}", .path.display())]
    Open { path: PathBuf, message: String },

    #[error("invalid operation: {0}")]
    InvalidOperation(OperationError),

    #[error("invalid or unsafe relative path: «{0}»")]
    InvalidRelativePath(String),

    #[error("a deployment is pending; run «fh2mm repair» before continuing")]
    PendingDeployment,

    #[error(
        "could not create the hardlink from {} to {}: {message}",
        .from.display(),
        .target.display()
    )]
    Hardlink {
        from: PathBuf,
        target: PathBuf,
        message: String,
    },

    #[error("the mod file does not exist: {}", .0.display())]
    ModFileMissing(PathBuf),

    #[error("unsupported archive format: «{0}»; only .zip, .7z and .rar files are accepted")]
    UnsupportedArchive(String),

    #[error("could not read the ZIP file {}: {message}", .path.display())]
    Zip {
        path: PathBuf,
        context: ArchiveContext,
        message: String,
    },

    #[error("could not write the ZIP file {}: {message}", .path.display())]
    ZipWrite { path: PathBuf, message: String },

    #[error("could not read the 7z file {}: {message}", .path.display())]
    SevenZ {
        path: PathBuf,
        context: ArchiveContext,
        message: String,
    },

    #[error("could not read the RAR file {}: {message}", .path.display())]
    Rar {
        path: PathBuf,
        context: ArchiveContext,
        message: String,
    },

    #[error("the archive contains an unsafe entry: «{0}»")]
    UnsafeEntry(String),

    #[error("the file {} is not a .fh2profile file", .path.display())]
    InvalidProfileFormat { path: PathBuf },

    #[error("unsupported .fh2profile version {version} in {}", .path.display())]
    UnsupportedProfileVersion { path: PathBuf, version: u32 },

    #[error("the archive {} does not contain a save set", .path.display())]
    MissingSaveSetInArchive { path: PathBuf },

    #[error("could not process the profile file {}: {message}", .path.display())]
    ProfileArchive { path: PathBuf, message: String },

    #[error("could not write TOML to {}: {source}", .path.display())]
    TomlSerialize {
        path: PathBuf,
        #[source]
        source: toml::ser::Error,
    },

    #[error("could not read TOML from {}: {source}", .path.display())]
    TomlDeserialize {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("could not write JSON to {}: {source}", .path.display())]
    JsonSerialize {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("could not read JSON from {}: {source}", .path.display())]
    JsonDeserialize {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("Steam was not found in the registry; open Steam once or pass --game-dir")]
    SteamNotFound,

    #[error("could not open the Steam URL «{url}»: {message}")]
    Launch { url: String, message: String },

    #[error("the game is running; close it before deploying, restoring or launching")]
    GameRunning,

    #[error("invalid game definition: {0}")]
    GameDefinition(GameDefinitionError),

    #[error("the game executable does not exist: {}", .0.display())]
    GameExeMissing(PathBuf),

    #[error("the game has no Steam AppID, so it cannot be launched through Steam")]
    NoSteamAppId,

    #[error("could not start {}: {message}", .path.display())]
    Spawn { path: PathBuf, message: String },

    #[error("could not check for updates: {message}")]
    UpdateRequest { message: String },

    #[error("the update server answered with HTTP status {status}")]
    UpdateStatus { status: u16 },

    #[error("invalid update response: {message}")]
    UpdateResponse { message: String },

    #[error("not a portable data folder or ZIP: {}", .0.display())]
    InvalidImportSource(PathBuf),

    #[error("unsupported data export format {version} in {}", .path.display())]
    UnsupportedImportFormat { path: PathBuf, version: u32 },
}

impl Error {
    /// Wraps an I/O error together with the path that caused it.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// Catalog key (`error.<variant>`) for this error.
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::MissingDataDir => "error.missing_data_dir",
            Self::CurrentExe(_) => "error.current_exe",
            Self::InvalidExePath(_) => "error.invalid_exe_path",
            Self::InvalidPath(_) => "error.invalid_path",
            Self::Io { .. } => "error.io",
            Self::InvalidId(_) => "error.invalid_id",
            Self::InvalidName(_) => "error.invalid_name",
            Self::AlreadyExists { .. } => "error.already_exists",
            Self::NotFound { .. } => "error.not_found",
            Self::InvalidGameDir(_) => "error.invalid_game_dir",
            Self::DuplicateGameDir { .. } => "error.duplicate_game_dir",
            Self::ActiveProfile(_) => "error.active_profile",
            Self::ActiveSaveSet(_) => "error.active_save_set",
            Self::SavesNotAdopted => "error.saves_not_adopted",
            Self::Open { .. } => "error.open",
            Self::InvalidOperation(operation) => operation.i18n_key(),
            Self::InvalidRelativePath(_) => "error.invalid_relative_path",
            Self::PendingDeployment => "error.pending_deployment",
            Self::Hardlink { .. } => "error.hardlink",
            Self::ModFileMissing(_) => "error.mod_file_missing",
            Self::UnsupportedArchive(_) => "error.unsupported_archive",
            Self::Zip { context, .. } => context.i18n_key(),
            Self::ZipWrite { .. } => "error.zip_write",
            Self::SevenZ { context, .. } => context.i18n_key(),
            Self::Rar { context, .. } => context.i18n_key(),
            Self::UnsafeEntry(_) => "error.unsafe_entry",
            Self::InvalidProfileFormat { .. } => "error.invalid_profile_format",
            Self::UnsupportedProfileVersion { .. } => "error.unsupported_profile_version",
            Self::MissingSaveSetInArchive { .. } => "error.missing_save_set_in_archive",
            Self::ProfileArchive { .. } => "error.profile_archive",
            Self::TomlSerialize { .. } => "error.toml_serialize",
            Self::TomlDeserialize { .. } => "error.toml_deserialize",
            Self::JsonSerialize { .. } => "error.json_serialize",
            Self::JsonDeserialize { .. } => "error.json_deserialize",
            Self::SteamNotFound => "error.steam_not_found",
            Self::Launch { .. } => "error.launch",
            Self::GameRunning => "error.game_running",
            Self::GameDefinition(definition) => definition.i18n_key(),
            Self::GameExeMissing(_) => "error.game_exe_missing",
            Self::NoSteamAppId => "error.no_steam_app_id",
            Self::Spawn { .. } => "error.spawn",
            Self::UpdateRequest { .. } => "error.update_request",
            Self::UpdateStatus { .. } => "error.update_status",
            Self::UpdateResponse { .. } => "error.update_response",
            Self::InvalidImportSource(_) => "error.invalid_import_source",
            Self::UnsupportedImportFormat { .. } => "error.unsupported_import_format",
        }
    }

    /// Entity referenced by `AlreadyExists` / `NotFound`, translated separately.
    pub fn entity_kind(&self) -> Option<EntityKind> {
        match self {
            Self::AlreadyExists { kind, .. } | Self::NotFound { kind, .. } => Some(*kind),
            _ => None,
        }
    }

    /// Values for the placeholders of [`Error::i18n_key`].
    pub fn i18n_args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::MissingDataDir
            | Self::PendingDeployment
            | Self::SteamNotFound
            | Self::SavesNotAdopted
            | Self::GameRunning
            | Self::NoSteamAppId => Vec::new(),
            Self::InvalidImportSource(path) => vec![("path", path.display().to_string())],
            Self::UnsupportedImportFormat { path, version } => vec![
                ("path", path.display().to_string()),
                ("version", version.to_string()),
            ],
            Self::CurrentExe(message) => vec![("message", message.clone())],
            Self::InvalidExePath(path)
            | Self::InvalidPath(path)
            | Self::InvalidGameDir(path)
            | Self::GameExeMissing(path)
            | Self::ModFileMissing(path) => vec![("path", path.display().to_string())],
            Self::GameDefinition(definition) => definition.i18n_args(),
            Self::Spawn { path, message } => vec![
                ("path", path.display().to_string()),
                ("message", message.clone()),
            ],
            Self::Io { path, source } => vec![
                ("path", path.display().to_string()),
                ("source", source.to_string()),
            ],
            Self::InvalidId(id) | Self::ActiveProfile(id) | Self::ActiveSaveSet(id) => {
                vec![("id", id.clone())]
            }
            Self::InvalidName(name) => vec![("name", name.clone())],
            Self::AlreadyExists { id, .. } | Self::NotFound { id, .. } => {
                vec![("id", id.clone())]
            }
            Self::DuplicateGameDir { existing } => vec![("existing", existing.clone())],
            Self::InvalidOperation(operation) => operation.i18n_args(),
            Self::InvalidRelativePath(path) => vec![("path", path.clone())],
            Self::Hardlink {
                from,
                target,
                message,
            } => vec![
                ("from", from.display().to_string()),
                ("target", target.display().to_string()),
                ("message", message.clone()),
            ],
            Self::UnsupportedArchive(extension) => vec![("extension", extension.clone())],
            Self::Zip { path, message, .. }
            | Self::ZipWrite { path, message }
            | Self::SevenZ { path, message, .. }
            | Self::Rar { path, message, .. } => vec![
                ("path", path.display().to_string()),
                ("message", message.clone()),
            ],
            Self::UnsafeEntry(entry) => vec![("entry", entry.clone())],
            Self::InvalidProfileFormat { path } | Self::MissingSaveSetInArchive { path } => {
                vec![("path", path.display().to_string())]
            }
            Self::UnsupportedProfileVersion { path, version } => vec![
                ("path", path.display().to_string()),
                ("version", version.to_string()),
            ],
            Self::ProfileArchive { path, message } => vec![
                ("path", path.display().to_string()),
                ("message", message.clone()),
            ],
            Self::TomlSerialize { path, source } => vec![
                ("path", path.display().to_string()),
                ("source", source.to_string()),
            ],
            Self::TomlDeserialize { path, source } => vec![
                ("path", path.display().to_string()),
                ("source", source.to_string()),
            ],
            Self::JsonSerialize { path, source } => vec![
                ("path", path.display().to_string()),
                ("source", source.to_string()),
            ],
            Self::JsonDeserialize { path, source } => vec![
                ("path", path.display().to_string()),
                ("source", source.to_string()),
            ],
            Self::Launch { url, message } => {
                vec![("url", url.clone()), ("message", message.clone())]
            }
            Self::Open { path, message } => vec![
                ("path", path.display().to_string()),
                ("message", message.clone()),
            ],
            Self::UpdateRequest { message } | Self::UpdateResponse { message } => {
                vec![("message", message.clone())]
            }
            Self::UpdateStatus { status } => vec![("status", status.to_string())],
        }
    }
}

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn assert_translated(key: &str) {
        for code in ["es", "en"] {
            let translator = Translator::load(None, code);
            assert_ne!(translator.t(key), key, "missing key {key} in {code}");
        }
    }

    #[test]
    fn operation_error_keys_exist_in_both_languages() {
        let operations = [
            OperationError::PluginEntryWithoutName {
                origin: String::new(),
            },
            OperationError::PluginsListMissing {
                origin: String::new(),
            },
            OperationError::PluginsListParse {
                origin: String::new(),
                message: String::new(),
            },
            OperationError::PluginsListWrite {
                message: String::new(),
            },
            OperationError::NoGameFiles,
            OperationError::DuplicatePaths {
                path: String::new(),
            },
            OperationError::NoFreeDownloadName,
            OperationError::NoTempImportDir,
            OperationError::IgnoredFileNotSaved,
            OperationError::WriteIsRemoval,
            OperationError::DirectoryWhereFileExpected {
                path: String::new(),
            },
            OperationError::DeploymentMethodMissing {
                path: String::new(),
            },
            OperationError::PreviousStateMissing {
                path: String::new(),
            },
            OperationError::SameProfile,
            OperationError::PositionOutOfRange { max: 1 },
            OperationError::SameSaveSet,
            OperationError::UnexpectedSaveLink {
                path: String::new(),
                target: String::new(),
            },
            OperationError::DirectLaunchUnsupported,
            OperationError::NoFreeNameWhileCopying,
            OperationError::GameFileHardlinked {
                path: String::new(),
            },
            OperationError::GameFilesAlreadyModded {
                path: String::new(),
            },
            OperationError::MultiVolumeRar,
            OperationError::InvalidSwitchState,
        ];
        for operation in operations {
            assert_translated(operation.i18n_key());
            let _ = operation.i18n_args();
        }
    }

    #[test]
    fn game_definition_error_keys_exist_in_both_languages() {
        let errors = [
            GameDefinitionError::WrongId {
                file: String::new(),
                found: String::new(),
                expected: String::new(),
            },
            GameDefinitionError::EmptyField {
                field: "content_root",
            },
            GameDefinitionError::UnsafeRelative {
                field: "content_root",
                value: String::new(),
            },
        ];
        for error in errors {
            assert_translated(error.i18n_key());
            let _ = error.i18n_args();
        }
    }

    #[test]
    fn update_error_keys_exist_in_both_languages() {
        let errors = [
            Error::UpdateRequest {
                message: String::new(),
            },
            Error::UpdateStatus { status: 404 },
            Error::UpdateResponse {
                message: String::new(),
            },
        ];
        for error in errors {
            assert_translated(error.i18n_key());
            let _ = error.i18n_args();
        }
    }

    #[test]
    fn archive_context_keys_exist_in_both_languages() {
        let contexts = [
            ArchiveContext::InvalidZip,
            ArchiveContext::ReadEntry,
            ArchiveContext::InvalidEntryName,
            ArchiveContext::InvalidSevenZ,
            ArchiveContext::ExtractSevenZ,
            ArchiveContext::InvalidRar,
            ArchiveContext::ExtractRar,
            ArchiveContext::EncryptedRar,
        ];
        for context in contexts {
            assert_translated(context.i18n_key());
        }
    }
}
