//! Export and import of portable data between installations (Windows ↔ Linux).
//!
//! Only user data travels: game definitions, the shared mod library of each
//! game, instances with their profiles and save sets. Configuration, deployment
//! state, logs, downloads and temporary files stay on each machine. The import
//! validates every path with the same rules as archive extraction, backs up
//! the affected data first and never touches a game folder.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::clock::{now_for_export, now_for_path, now_rfc3339};
use crate::error::{Error, OperationError, Result};
use crate::paths;
use crate::toml_io;

/// Format version written in the archive marker.
pub const FORMAT_VERSION: u32 = 1;
const MARKER: &str = "fh2mm-data.toml";

/// Categories that can be exported or imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataCategories {
    pub defs: bool,
    pub mods: bool,
    pub instances: bool,
    pub savesets: bool,
}

impl Default for DataCategories {
    fn default() -> Self {
        Self::all()
    }
}

impl DataCategories {
    /// Every category selected.
    pub const fn all() -> Self {
        Self {
            defs: true,
            mods: true,
            instances: true,
            savesets: true,
        }
    }

    /// `true` when at least one category is selected.
    pub fn any(self) -> bool {
        self.defs || self.mods || self.instances || self.savesets
    }
}

/// Number of items found per category.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataSummary {
    pub defs: usize,
    pub mods: usize,
    pub instances: usize,
    pub savesets: usize,
}

impl DataSummary {
    /// Categories that have at least one item in the source.
    pub fn present(&self) -> DataCategories {
        DataCategories {
            defs: self.defs > 0,
            mods: self.mods > 0,
            instances: self.instances > 0,
            savesets: self.savesets > 0,
        }
    }

    /// `true` when no category has items.
    pub fn is_empty(&self) -> bool {
        self.defs == 0 && self.mods == 0 && self.instances == 0 && self.savesets == 0
    }
}

/// Outcome of exporting the data root to a ZIP file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub path: PathBuf,
    pub files: usize,
    pub summary: DataSummary,
}

/// Non-fatal problem found while importing data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportWarning {
    InvalidFile { path: String },
    MissingGameDir { instance: String, path: String },
    ActiveSaveSet { instance: String, save_set: String },
    MissingInstance { instance: String },
}

impl ImportWarning {
    /// Catalog key for this warning.
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::InvalidFile { .. } => "warning.import_invalid_file",
            Self::MissingGameDir { .. } => "warning.import_missing_game_dir",
            Self::ActiveSaveSet { .. } => "warning.import_active_save_set",
            Self::MissingInstance { .. } => "warning.import_missing_instance",
        }
    }

    /// Values for the placeholders of [`ImportWarning::i18n_key`].
    pub fn i18n_args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::InvalidFile { path } => vec![("path", path.clone())],
            Self::MissingGameDir { instance, path } => {
                vec![("instance", instance.clone()), ("path", path.clone())]
            }
            Self::ActiveSaveSet { instance, save_set } => vec![
                ("instance", instance.clone()),
                ("save_set", save_set.clone()),
            ],
            Self::MissingInstance { instance } => vec![("instance", instance.clone())],
        }
    }
}

/// Outcome of importing data from a ZIP file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Directory where the previous data was backed up (also holds the report).
    pub backup: PathBuf,
    pub imported: DataSummary,
    pub overwritten: Vec<String>,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Debug, Serialize, Deserialize)]
struct DataMarker {
    format: u32,
    #[serde(default)]
    exported_at: String,
}

#[derive(Debug, Serialize)]
struct ImportLog {
    format: u32,
    imported_at: String,
    imported: DataSummary,
    overwritten: Vec<String>,
    skipped: Vec<String>,
    warnings: Vec<String>,
}

/// Suggested file name for exporting data, e.g. `fh2mm-data-20261221_1900.zip`.
pub fn export_file_name() -> String {
    format!("fh2mm-data-{}.zip", now_for_export())
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

/// Exports the user data of `data_root` into the ZIP file `dest`.
pub fn export(data_root: &Path, dest: &Path) -> Result<ExportReport> {
    let (entries, summary) = collect_export(data_root)?;
    let marker = DataMarker {
        format: FORMAT_VERSION,
        exported_at: now_rfc3339(),
    };
    let marker_text = toml::to_string(&marker).map_err(|source| Error::TomlSerialize {
        path: dest.to_path_buf(),
        source,
    })?;

    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        paths::ensure_dir(parent)?;
    }
    let file = File::create(dest).map_err(|source| Error::io(dest, source))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let zip_error = |message: String| Error::ZipWrite {
        path: dest.to_path_buf(),
        message,
    };

    writer
        .start_file(MARKER, options)
        .map_err(|err| zip_error(err.to_string()))?;
    writer
        .write_all(marker_text.as_bytes())
        .map_err(|source| Error::io(dest, source))?;
    for (name, path) in &entries {
        writer
            .start_file(name.as_str(), options)
            .map_err(|err| zip_error(err.to_string()))?;
        let mut source = File::open(path).map_err(|source| Error::io(path, source))?;
        io::copy(&mut source, &mut writer).map_err(|source| Error::io(dest, source))?;
    }
    writer.finish().map_err(|err| zip_error(err.to_string()))?;

    tracing::info!(
        path = %dest.display(),
        files = entries.len(),
        "portable data exported"
    );
    Ok(ExportReport {
        path: dest.to_path_buf(),
        files: entries.len(),
        summary,
    })
}

fn collect_export(data_root: &Path) -> Result<(Vec<(String, PathBuf)>, DataSummary)> {
    let mut entries = Vec::new();
    let mut summary = DataSummary::default();

    let games_dir = paths::games_dir(data_root);
    if games_dir.is_dir() {
        for entry in sorted_entries(&games_dir)? {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if is_hidden(name) || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if !name.to_ascii_lowercase().ends_with(".toml") {
                continue;
            }
            entries.push((format!("games/{name}"), entry.path()));
            summary.defs += 1;
        }
    }

    for game in subdirs(&games_dir)? {
        let Some(game_id) = game.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_hidden(game_id) || !paths::is_valid_id(game_id) {
            continue;
        }
        let mods_dir = paths::mods_dir(&game);
        for module in subdirs(&mods_dir)? {
            let Some(mod_id) = module.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if is_hidden(mod_id)
                || !paths::is_valid_id(mod_id)
                || !paths::mod_toml(&module).is_file()
            {
                continue;
            }
            let prefix = format!("games/{game_id}/mods/{mod_id}");
            collect_tree(&module, &prefix, &mut entries)?;
            summary.mods += 1;
        }
    }

    let instances_dir = paths::instances_dir(data_root);
    for instance in subdirs(&instances_dir)? {
        let Some(instance_id) = instance.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_hidden(instance_id) || !paths::is_valid_id(instance_id) {
            continue;
        }
        let instance_toml = paths::instance_toml(&instance);
        if !instance_toml.is_file() {
            continue;
        }
        entries.push((
            format!("instances/{instance_id}/instance.toml"),
            instance_toml,
        ));
        summary.instances += 1;

        let profiles = paths::profiles_dir(&instance);
        collect_tree(
            &profiles,
            &format!("instances/{instance_id}/profiles"),
            &mut entries,
        )?;

        let savesets_dir = paths::savesets_dir(&instance);
        for set in subdirs(&savesets_dir)? {
            let Some(set_id) = set.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if is_hidden(set_id) || !paths::is_valid_id(set_id) {
                continue;
            }
            if !paths::saveset_toml(&set).is_file() {
                continue;
            }
            let prefix = format!("instances/{instance_id}/savesets/{set_id}");
            collect_tree(&set, &prefix, &mut entries)?;
            summary.savesets += 1;
        }
    }

    Ok((entries, summary))
}

fn collect_tree(dir: &Path, prefix: &str, entries: &mut Vec<(String, PathBuf)>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in sorted_entries(dir)? {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if is_hidden(name) {
            continue;
        }
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|source| Error::io(&path, source))?;
        if file_type.is_symlink() {
            return Err(Error::UnsafeEntry(format!("{prefix}/{name}")));
        }
        if file_type.is_dir() {
            collect_tree(&path, &format!("{prefix}/{name}"), entries)?;
        } else if file_type.is_file() {
            entries.push((format!("{prefix}/{name}"), path));
        }
    }
    Ok(())
}

fn sorted_entries(dir: &Path) -> Result<Vec<fs::DirEntry>> {
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir)
        .map_err(|source| Error::io(dir, source))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|source| Error::io(dir, source))?;
    entries.sort_by_key(|entry| entry.file_name());
    Ok(entries)
}

fn subdirs(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut dirs = Vec::new();
    for entry in sorted_entries(dir)? {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            dirs.push(entry.path());
        }
    }
    Ok(dirs)
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

// ---------------------------------------------------------------------------
// Inspect
// ---------------------------------------------------------------------------

/// Inspects a source (portable folder or exported ZIP) without writing to the
/// data root.
pub fn inspect_source(source: &Path) -> Result<DataSummary> {
    if source.is_dir() {
        let root = resolve_data_root(source)?;
        return summary_of(&root);
    }
    if !source.is_file() {
        return Err(Error::InvalidImportSource(source.to_path_buf()));
    }
    let file = File::open(source).map_err(|error| Error::io(source, error))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| crate::archive::zip_entry_error(source, error))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| crate::archive::zip_entry_error(source, error))?;
        let raw = entry
            .name()
            .map_err(|error| crate::archive::zip_entry_error(source, error))?
            .into_owned();
        let normalized = raw.replace('\\', "/");
        let trimmed = normalized.trim_end_matches('/');
        if !trimmed.is_empty() && paths::validate_relative(trimmed).is_err() {
            return Err(Error::UnsafeEntry(raw));
        }
        names.push(normalized);
    }
    let Some(prefix) = detect_zip_prefix(&names) else {
        return Err(Error::InvalidImportSource(source.to_path_buf()));
    };
    let names: Vec<String> = names
        .into_iter()
        .filter_map(|name| {
            let trimmed = name.trim_end_matches('/');
            if trimmed.is_empty() {
                return None;
            }
            let relative = trimmed.strip_prefix(&prefix).unwrap_or(trimmed);
            Some(relative.to_string())
        })
        .collect();
    Ok(summary_from_names(&names))
}

fn detect_zip_prefix(names: &[String]) -> Option<String> {
    let has = |prefix: &str| {
        let games = format!("{prefix}games");
        let instances = format!("{prefix}instances");
        let marker = format!("{prefix}{MARKER}");
        names.iter().any(|name| {
            name == &marker
                || name == &games
                || name.starts_with(&format!("{games}/"))
                || name == &instances
                || name.starts_with(&format!("{instances}/"))
        })
    };
    if has("") {
        Some(String::new())
    } else if has("data/") {
        Some("data/".to_string())
    } else {
        None
    }
}

fn summary_from_names(names: &[String]) -> DataSummary {
    let mut summary = DataSummary::default();
    let mut mods: Vec<(String, String)> = Vec::new();
    let mut instances: Vec<String> = Vec::new();
    let mut savesets: Vec<(String, String)> = Vec::new();

    for name in names {
        let parts: Vec<&str> = name.split('/').collect();
        if parts.iter().any(|part| is_hidden(part)) {
            continue;
        }
        match parts.as_slice() {
            ["games", file] if file.to_ascii_lowercase().ends_with(".toml") => {
                summary.defs += 1;
            }
            ["games", game, "mods", module, "mod.toml"] => {
                let pair = (game.to_string(), module.to_string());
                if paths::is_valid_id(game) && paths::is_valid_id(module) && !mods.contains(&pair) {
                    mods.push(pair);
                }
            }
            ["instances", instance, "instance.toml"] => {
                if paths::is_valid_id(instance) && !instances.iter().any(|id| id == instance) {
                    instances.push(instance.to_string());
                }
            }
            ["instances", instance, "savesets", set, "saveset.toml"] => {
                let pair = (instance.to_string(), set.to_string());
                if paths::is_valid_id(instance)
                    && paths::is_valid_id(set)
                    && !savesets.contains(&pair)
                {
                    savesets.push(pair);
                }
            }
            _ => {}
        }
    }
    summary.mods = mods.len();
    summary.instances = instances.len();
    summary.savesets = savesets.len();
    summary
}

fn summary_of(root: &Path) -> Result<DataSummary> {
    let mut summary = DataSummary::default();
    let games_dir = paths::games_dir(root);
    if games_dir.is_dir() {
        for entry in sorted_entries(&games_dir)? {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !is_hidden(name)
                && name.to_ascii_lowercase().ends_with(".toml")
                && entry.file_type().is_ok_and(|kind| kind.is_file())
            {
                summary.defs += 1;
            }
        }
    }
    for game in subdirs(&games_dir)? {
        let Some(game_id) = game.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !paths::is_valid_id(game_id) {
            continue;
        }
        for module in subdirs(&paths::mods_dir(&game))? {
            let Some(mod_id) = module.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if paths::is_valid_id(mod_id) && paths::mod_toml(&module).is_file() {
                summary.mods += 1;
            }
        }
    }
    for instance in subdirs(&paths::instances_dir(root))? {
        let Some(instance_id) = instance.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !paths::is_valid_id(instance_id) || !paths::instance_toml(&instance).is_file() {
            continue;
        }
        summary.instances += 1;
        for set in subdirs(&paths::savesets_dir(&instance))? {
            let Some(set_id) = set.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if paths::is_valid_id(set_id) && paths::saveset_toml(&set).is_file() {
                summary.savesets += 1;
            }
        }
    }
    Ok(summary)
}

fn resolve_data_root(dir: &Path) -> Result<PathBuf> {
    if !dir.is_dir() {
        return Err(Error::InvalidImportSource(dir.to_path_buf()));
    }
    let nested = dir.join(paths::DATA_DIR);
    if looks_like_data_root(&nested) {
        return Ok(nested);
    }
    if looks_like_data_root(dir) {
        return Ok(dir.to_path_buf());
    }
    Err(Error::InvalidImportSource(dir.to_path_buf()))
}

fn looks_like_data_root(dir: &Path) -> bool {
    dir.is_dir()
        && (dir.join("games").is_dir()
            || dir.join("instances").is_dir()
            || dir.join("config.toml").is_file()
            || dir.join(MARKER).is_file())
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

struct StagedSource {
    root: PathBuf,
    temp: Option<PathBuf>,
}

impl StagedSource {
    fn open(source: &Path) -> Result<Self> {
        if source.is_dir() {
            let root = resolve_data_root(source)?;
            return Ok(Self { root, temp: None });
        }
        if !source.is_file() {
            return Err(Error::InvalidImportSource(source.to_path_buf()));
        }
        let temp = unique_temp_dir()?;
        if let Err(err) = crate::archive::extract_zip_safe(source, &temp) {
            let _ = fs::remove_dir_all(&temp);
            return Err(err);
        }
        let root = match resolve_data_root(&temp) {
            Ok(root) => root,
            Err(err) => {
                let _ = fs::remove_dir_all(&temp);
                return Err(err);
            }
        };
        Ok(Self {
            root,
            temp: Some(temp),
        })
    }
}

impl Drop for StagedSource {
    fn drop(&mut self) {
        if let Some(dir) = &self.temp {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn unique_temp_dir() -> Result<PathBuf> {
    let base = std::env::temp_dir();
    let stamp = now_for_path();
    let mut candidate = base.join(format!("fh2mm-data-{}-{stamp}", std::process::id()));
    let mut counter = 2;
    while candidate.exists() {
        candidate = base.join(format!(
            "fh2mm-data-{}-{stamp}-{counter}",
            std::process::id()
        ));
        counter += 1;
    }
    paths::ensure_dir(&candidate)?;
    Ok(candidate)
}

/// Imports the selected categories from `source` into `data_root`.
///
/// Existing data affected by the selection is backed up first under
/// `<data_root>/state/backup/import-<stamp>/`, together with a `report.toml`.
pub fn import_data(
    data_root: &Path,
    source: &Path,
    categories: DataCategories,
) -> Result<ImportReport> {
    if !categories.any() {
        return Err(Error::InvalidOperation(OperationError::NoDataSelected));
    }
    let staged = StagedSource::open(source)?;
    let root = &staged.root;

    let marker_file = root.join(MARKER);
    if marker_file.is_file() {
        let marker: DataMarker = toml_io::read(&marker_file)?;
        if marker.format > FORMAT_VERSION {
            return Err(Error::UnsupportedImportFormat {
                path: source.to_path_buf(),
                version: marker.format,
            });
        }
    }

    let backup = backup_current(data_root, categories)?;
    let mut report = ImportReport {
        backup: backup.clone(),
        imported: DataSummary::default(),
        overwritten: Vec::new(),
        warnings: Vec::new(),
    };
    let mut skipped = Vec::new();
    let mut touched_instances: Vec<String> = Vec::new();

    if categories.defs {
        import_defs(root, data_root, &mut report, &mut skipped)?;
    }
    if categories.mods {
        import_mods(root, data_root, &mut report, &mut skipped)?;
    }
    if categories.instances {
        import_instances(
            root,
            data_root,
            &mut report,
            &mut skipped,
            &mut touched_instances,
        )?;
    }
    if categories.savesets {
        import_savesets(
            root,
            data_root,
            &mut report,
            &mut skipped,
            &mut touched_instances,
        )?;
    }

    for instance_id in &touched_instances {
        let instance = match crate::instance::load(data_root, instance_id) {
            Ok(instance) => instance,
            Err(_) => continue,
        };
        if !instance.game_dir.is_dir() {
            report.warnings.push(ImportWarning::MissingGameDir {
                instance: instance.id.clone(),
                path: instance.game_dir.display().to_string(),
            });
        }
        if let Some(set) = instance.active_save_set {
            report.warnings.push(ImportWarning::ActiveSaveSet {
                instance: instance.id,
                save_set: set,
            });
        }
    }

    let log = ImportLog {
        format: FORMAT_VERSION,
        imported_at: now_rfc3339(),
        imported: report.imported,
        overwritten: report.overwritten.clone(),
        skipped,
        warnings: report
            .warnings
            .iter()
            .map(|warning| warning.i18n_key().to_string())
            .collect(),
    };
    toml_io::write(&backup.join("report.toml"), &log)?;

    tracing::info!(
        backup = %backup.display(),
        defs = report.imported.defs,
        mods = report.imported.mods,
        instances = report.imported.instances,
        savesets = report.imported.savesets,
        "portable data imported"
    );
    Ok(report)
}

fn backup_current(data_root: &Path, categories: DataCategories) -> Result<PathBuf> {
    let base = data_root
        .join("state")
        .join("backup")
        .join(format!("import-{}", now_for_path()));
    let mut backup = base.clone();
    let mut counter = 2;
    while backup.exists() {
        backup = base.with_file_name(format!("import-{}-{counter}", now_for_path()));
        counter += 1;
    }
    paths::ensure_dir(&backup)?;

    let games_dir = paths::games_dir(data_root);
    if categories.defs && games_dir.is_dir() {
        let dest = backup.join("games");
        for entry in sorted_entries(&games_dir)? {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !is_hidden(name)
                && name.to_ascii_lowercase().ends_with(".toml")
                && entry.file_type().is_ok_and(|kind| kind.is_file())
            {
                paths::ensure_dir(&dest)?;
                crate::fsutil::copy_file_atomic(&entry.path(), &dest.join(name))?;
            }
        }
    }
    if categories.mods {
        for game in subdirs(&games_dir)? {
            let Some(game_id) = game.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if is_hidden(game_id) || !paths::is_valid_id(game_id) {
                continue;
            }
            for module in subdirs(&paths::mods_dir(&game))? {
                let Some(mod_id) = module.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                if is_hidden(mod_id)
                    || !paths::is_valid_id(mod_id)
                    || !paths::mod_toml(&module).is_file()
                {
                    continue;
                }
                let dest = backup.join("games").join(game_id).join("mods").join(mod_id);
                copy_tree(&module, &dest)?;
            }
        }
    }
    for instance in subdirs(&paths::instances_dir(data_root))? {
        let Some(instance_id) = instance.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_hidden(instance_id) || !paths::is_valid_id(instance_id) {
            continue;
        }
        if categories.instances && paths::instance_toml(&instance).is_file() {
            let dest = backup.join("instances").join(instance_id);
            paths::ensure_dir(&dest)?;
            crate::fsutil::copy_file_atomic(
                &paths::instance_toml(&instance),
                &paths::instance_toml(&dest),
            )?;
            let profiles = paths::profiles_dir(&instance);
            if profiles.is_dir() {
                copy_tree(&profiles, &dest.join("profiles"))?;
            }
        }
        if categories.savesets {
            let savesets_dir = paths::savesets_dir(&instance);
            for set in subdirs(&savesets_dir)? {
                let Some(set_id) = set.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                if is_hidden(set_id)
                    || !paths::is_valid_id(set_id)
                    || !paths::saveset_toml(&set).is_file()
                {
                    continue;
                }
                let dest = backup
                    .join("instances")
                    .join(instance_id)
                    .join("savesets")
                    .join(set_id);
                copy_tree(&set, &dest)?;
            }
        }
    }
    Ok(backup)
}

fn import_defs(
    root: &Path,
    data_root: &Path,
    report: &mut ImportReport,
    skipped: &mut Vec<String>,
) -> Result<()> {
    let games_dir = paths::games_dir(root);
    if !games_dir.is_dir() {
        return Ok(());
    }
    let dest_dir = paths::games_dir(data_root);
    for entry in sorted_entries(&games_dir)? {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if is_hidden(name)
            || !entry.file_type().is_ok_and(|kind| kind.is_file())
            || !name.to_ascii_lowercase().ends_with(".toml")
        {
            continue;
        }
        let relative = format!("games/{name}");
        let stem = name.trim_end_matches(".toml");
        let definition = match toml_io::read::<crate::game::GameDefinition>(&entry.path()) {
            Ok(definition) if definition.id.eq_ignore_ascii_case(stem) => definition,
            Ok(_) => {
                skipped.push(relative.clone());
                report
                    .warnings
                    .push(ImportWarning::InvalidFile { path: relative });
                continue;
            }
            Err(_) => {
                skipped.push(relative.clone());
                report
                    .warnings
                    .push(ImportWarning::InvalidFile { path: relative });
                continue;
            }
        };
        if definition.validate().is_err() {
            skipped.push(relative.clone());
            report
                .warnings
                .push(ImportWarning::InvalidFile { path: relative });
            continue;
        }
        paths::ensure_dir(&dest_dir)?;
        let destination = dest_dir.join(name);
        if destination.exists() {
            report.overwritten.push(relative);
        }
        crate::fsutil::copy_file_atomic(&entry.path(), &destination)?;
        report.imported.defs += 1;
    }
    Ok(())
}

fn import_mods(
    root: &Path,
    data_root: &Path,
    report: &mut ImportReport,
    skipped: &mut Vec<String>,
) -> Result<()> {
    let games_dir = paths::games_dir(root);
    for game in subdirs(&games_dir)? {
        let Some(game_id) = game.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_hidden(game_id) || !paths::is_valid_id(game_id) {
            continue;
        }
        for module in subdirs(&paths::mods_dir(&game))? {
            let Some(mod_id) = module.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if is_hidden(mod_id) || !paths::is_valid_id(mod_id) {
                continue;
            }
            if !paths::mod_toml(&module).is_file() {
                continue;
            }
            let relative = format!("games/{game_id}/mods/{mod_id}");
            match toml_io::read::<crate::modpack::Mod>(&paths::mod_toml(&module)) {
                Ok(module_info) if module_info.id == mod_id => {}
                _ => {
                    skipped.push(relative.clone());
                    report
                        .warnings
                        .push(ImportWarning::InvalidFile { path: relative });
                    continue;
                }
            }
            let library = paths::game_library_dir(data_root, game_id);
            let destination = paths::mod_dir(&library, mod_id);
            if destination.exists() {
                report.overwritten.push(relative);
            }
            if let Some(parent) = destination.parent() {
                paths::ensure_dir(parent)?;
            }
            crate::fsutil::replace_dir(&destination, |staging| copy_tree(&module, staging))?;
            report.imported.mods += 1;
        }
    }
    Ok(())
}

fn import_instances(
    root: &Path,
    data_root: &Path,
    report: &mut ImportReport,
    skipped: &mut Vec<String>,
    touched: &mut Vec<String>,
) -> Result<()> {
    for instance in subdirs(&paths::instances_dir(root))? {
        let Some(instance_id) = instance.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_hidden(instance_id) || !paths::is_valid_id(instance_id) {
            continue;
        }
        let source_toml = paths::instance_toml(&instance);
        if !source_toml.is_file() {
            continue;
        }
        let relative = format!("instances/{instance_id}/instance.toml");
        match toml_io::read::<crate::instance::Instance>(&source_toml) {
            Ok(parsed) if parsed.id == instance_id => {}
            _ => {
                skipped.push(relative.clone());
                report
                    .warnings
                    .push(ImportWarning::InvalidFile { path: relative });
                continue;
            }
        }
        let destination = paths::instance_dir(data_root, instance_id);
        paths::ensure_dir(&destination)?;
        let destination_toml = paths::instance_toml(&destination);
        if destination_toml.exists() {
            report.overwritten.push(relative);
        }
        crate::fsutil::copy_file_atomic(&source_toml, &destination_toml)?;

        let source_profiles = paths::profiles_dir(&instance);
        for profile in subdirs(&source_profiles)? {
            let Some(profile_id) = profile.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if is_hidden(profile_id) || !paths::is_valid_id(profile_id) {
                continue;
            }
            let profile_toml = paths::profile_toml(&profile);
            if !profile_toml.is_file() {
                continue;
            }
            let relative = format!("instances/{instance_id}/profiles/{profile_id}/profile.toml");
            match toml_io::read::<crate::profile::Profile>(&profile_toml) {
                Ok(parsed) if parsed.id == profile_id => {}
                _ => {
                    skipped.push(relative.clone());
                    report
                        .warnings
                        .push(ImportWarning::InvalidFile { path: relative });
                    continue;
                }
            }
            let dest_profile = paths::profile_dir(&destination, profile_id);
            crate::fsutil::replace_dir(&dest_profile, |staging| copy_tree(&profile, staging))?;
        }
        if !touched.iter().any(|id| id == instance_id) {
            touched.push(instance_id.to_string());
        }
        report.imported.instances += 1;
    }
    Ok(())
}

fn import_savesets(
    root: &Path,
    data_root: &Path,
    report: &mut ImportReport,
    skipped: &mut Vec<String>,
    touched: &mut Vec<String>,
) -> Result<()> {
    for instance in subdirs(&paths::instances_dir(root))? {
        let Some(instance_id) = instance.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if is_hidden(instance_id) || !paths::is_valid_id(instance_id) {
            continue;
        }
        let source_sets = paths::savesets_dir(&instance);
        if !source_sets.is_dir() {
            continue;
        }
        let sets: Vec<PathBuf> = subdirs(&source_sets)?
            .into_iter()
            .filter(|set| paths::saveset_toml(set).is_file())
            .collect();
        if sets.is_empty() {
            continue;
        }
        let dest_instance = paths::instance_dir(data_root, instance_id);
        if !paths::instance_toml(&dest_instance).is_file() {
            report.warnings.push(ImportWarning::MissingInstance {
                instance: instance_id.to_string(),
            });
            continue;
        }
        for set in sets {
            let Some(set_id) = set.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if is_hidden(set_id) || !paths::is_valid_id(set_id) {
                continue;
            }
            let relative = format!("instances/{instance_id}/savesets/{set_id}/saveset.toml");
            match toml_io::read::<crate::saveset::SaveSet>(&paths::saveset_toml(&set)) {
                Ok(parsed) if parsed.id == set_id => {}
                _ => {
                    skipped.push(relative.clone());
                    report
                        .warnings
                        .push(ImportWarning::InvalidFile { path: relative });
                    continue;
                }
            }
            let destination = paths::saveset_dir(&dest_instance, set_id);
            if destination.exists() {
                report
                    .overwritten
                    .push(format!("instances/{instance_id}/savesets/{set_id}"));
            }
            if let Some(parent) = destination.parent() {
                paths::ensure_dir(parent)?;
            }
            crate::fsutil::replace_dir(&destination, |staging| copy_tree(&set, staging))?;
            if !touched.iter().any(|id| id == instance_id) {
                touched.push(instance_id.to_string());
            }
            report.imported.savesets += 1;
        }
    }
    Ok(())
}

/// Copies a directory tree with atomic file copies, skipping hidden entries.
fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    paths::ensure_dir(destination)?;
    for entry in sorted_entries(source)? {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if is_hidden(name) {
            continue;
        }
        let from = entry.path();
        let to = destination.join(name);
        let file_type = entry.file_type().map_err(|error| Error::io(&from, error))?;
        if file_type.is_symlink() {
            return Err(Error::UnsafeEntry(from.display().to_string()));
        }
        if file_type.is_dir() {
            copy_tree(&from, &to)?;
        } else if file_type.is_file() {
            crate::fsutil::copy_file_atomic(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn setup_source() -> (TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let game_dir = tmp.path().join("game");
        fs::create_dir_all(game_dir.join("www/js")).unwrap();
        fs::write(game_dir.join("www/js/rpg_core.js"), b"//").unwrap();
        fs::write(game_dir.join("Game.exe"), b"exe").unwrap();
        fs::create_dir_all(&data).unwrap();

        let mut definition = crate::game::draft(&game_dir);
        definition.id = "my-game".to_string();
        definition.name = "My Game".to_string();
        definition.write(&data).unwrap();

        let instance =
            crate::instance::create_for_game(&data, "Test", &game_dir, "my-game", "Default")
                .unwrap();
        crate::profile::create(&data, &instance.id, "second", "Second").unwrap();

        let library = paths::game_library_dir(&data, "my-game");
        let module = crate::modpack::Mod {
            id: "demo".to_string(),
            name: "Demo".to_string(),
            version: String::new(),
            source_archive: None,
            imported_at: String::new(),
            notes: String::new(),
            kind: crate::modpack::ModKind::Plugin,
            ignored_files: Vec::new(),
            files: Vec::new(),
        };
        module.write(&library).unwrap();
        let files_dir = paths::mod_files_dir(&paths::mod_dir(&library, "demo"));
        fs::create_dir_all(&files_dir).unwrap();
        fs::write(files_dir.join("a.js"), b"js").unwrap();
        fs::write(files_dir.join(".hidden"), b"tmp").unwrap();

        crate::saveset::create(&data, &instance.id, "slot", "Slot").unwrap();
        let set_dir = paths::saveset_dir(&paths::instance_dir(&data, &instance.id), "slot");
        let saves_dir = paths::saveset_saves_dir(&set_dir);
        fs::write(saves_dir.join("file.rpgsave"), b"save").unwrap();

        // Local-only files that must never travel.
        fs::write(data.join("config.toml"), "schema = 3\n").unwrap();
        let instance_dir = paths::instance_dir(&data, &instance.id);
        fs::write(paths::state_dir(&instance_dir).join("deployed.json"), b"{}").unwrap();
        fs::write(paths::backup_dir(&instance_dir).join("old.bak"), b"bak").unwrap();
        fs::write(paths::logs_dir(&instance_dir).join("log.txt"), b"log").unwrap();
        fs::write(paths::downloads_dir(&library).join("x.zip"), b"zip").unwrap();
        (tmp, data, game_dir)
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, content) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn roundtrip_export_import_and_backup() {
        let (tmp, source, _game_dir) = setup_source();
        let archive = tmp.path().join("export.zip");

        let exported = export(&source, &archive).unwrap();

        assert_eq!(exported.summary.defs, 1);
        assert_eq!(exported.summary.mods, 1);
        assert_eq!(exported.summary.instances, 1);
        assert_eq!(exported.summary.savesets, 1);
        assert!(exported.files >= 4);
        let inspected = inspect_source(&archive).unwrap();
        assert_eq!(inspected, exported.summary);

        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        let report = import_data(&target, &archive, DataCategories::all()).unwrap();

        assert_eq!(report.imported.defs, 1);
        assert_eq!(report.imported.mods, 1);
        assert_eq!(report.imported.instances, 1);
        assert_eq!(report.imported.savesets, 1);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert!(report.backup.join("report.toml").is_file());
        assert!(report.overwritten.is_empty());
        assert!(paths::games_dir(&target).join("my-game.toml").is_file());
        let target_mod = paths::mod_dir(&paths::game_library_dir(&target, "my-game"), "demo");
        assert!(paths::mod_files_dir(&target_mod).join("a.js").is_file());
        assert!(!paths::mod_files_dir(&target_mod).join(".hidden").exists());
        assert!(
            paths::instance_dir(&target, "test")
                .join("profiles/second/profile.toml")
                .is_file()
        );
        let set_saves = paths::saveset_saves_dir(&paths::saveset_dir(
            &paths::instance_dir(&target, "test"),
            "slot",
        ));
        assert_eq!(fs::read(set_saves.join("file.rpgsave")).unwrap(), b"save");
        // Local-only files stay out.
        assert!(!target.join("config.toml").exists());
        assert!(
            !paths::state_dir(&paths::instance_dir(&target, "test"))
                .join("deployed.json")
                .exists()
        );
        assert!(
            !paths::backup_dir(&paths::instance_dir(&target, "test"))
                .join("old.bak")
                .exists()
        );
        assert!(
            !paths::downloads_dir(&paths::game_library_dir(&target, "my-game"))
                .join("x.zip")
                .exists()
        );

        // A second import reports overwrites and backs up the previous data.
        let again = import_data(&target, &archive, DataCategories::all()).unwrap();
        assert!(!again.overwritten.is_empty());
        assert!(again.backup.join("games/my-game.toml").is_file());
        assert!(again.backup.join("report.toml").is_file());
    }

    #[test]
    fn imports_from_portable_folder_with_data_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let portable = tmp.path().join("portable");
        let data_dir = portable.join("data/games");
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(portable.join("portable.flag"), b"").unwrap();
        let definition = crate::game::builtin(crate::game::FH2_TERMINA_ID).unwrap();
        let text = toml::to_string(&definition).unwrap();
        fs::write(data_dir.join("fh2-termina.toml"), text).unwrap();

        let summary = inspect_source(&portable).unwrap();
        assert_eq!(summary.defs, 1);

        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        let report = import_data(
            &target,
            &portable,
            DataCategories {
                defs: true,
                mods: false,
                instances: false,
                savesets: false,
            },
        )
        .unwrap();
        assert_eq!(report.imported.defs, 1);
        assert!(paths::games_dir(&target).join("fh2-termina.toml").is_file());
    }

    #[test]
    fn imports_manual_zip_with_data_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let definition = crate::game::builtin(crate::game::FH2_TERMINA_ID).unwrap();
        let text = toml::to_string(&definition).unwrap();
        let archive = tmp.path().join("manual.zip");
        write_zip(
            &archive,
            &[("data/games/fh2-termina.toml", text.as_bytes())],
        );

        let summary = inspect_source(&archive).unwrap();
        assert_eq!(summary.defs, 1);

        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        let report = import_data(&target, &archive, DataCategories::all()).unwrap();
        assert_eq!(report.imported.defs, 1);
    }

    #[test]
    fn rejects_unsafe_zip_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("evil.zip");
        write_zip(&archive, &[("../evil.txt", b"evil")]);

        assert!(matches!(
            inspect_source(&archive),
            Err(Error::UnsafeEntry(_))
        ));
        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        assert!(matches!(
            import_data(&target, &archive, DataCategories::all()),
            Err(Error::UnsafeEntry(_))
        ));
        assert!(!tmp.path().join("evil.txt").exists());
    }

    #[test]
    fn skips_invalid_toml_with_warning() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        fs::create_dir_all(source.join("games")).unwrap();
        fs::write(source.join("games/broken.toml"), "id = [").unwrap();

        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        let report = import_data(&target, &source, DataCategories::all()).unwrap();

        assert_eq!(report.imported.defs, 0);
        assert_eq!(
            report.warnings,
            vec![ImportWarning::InvalidFile {
                path: "games/broken.toml".to_string()
            }]
        );
        assert!(!paths::games_dir(&target).join("broken.toml").exists());
    }

    #[test]
    fn warns_about_missing_game_dir_and_active_save_set() {
        let (tmp, source, game_dir) = setup_source();
        let instance = crate::instance::load(&source, "test").unwrap();
        crate::saveset::activate(&source, &instance.id, "slot").unwrap();
        let archive = tmp.path().join("export.zip");
        export(&source, &archive).unwrap();
        fs::remove_dir_all(&game_dir).unwrap();

        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        let report = import_data(&target, &archive, DataCategories::all()).unwrap();

        assert!(report.warnings.iter().any(|warning| matches!(
            warning,
            ImportWarning::MissingGameDir { instance, .. } if instance == "test"
        )));
        assert!(report.warnings.iter().any(|warning| matches!(
            warning,
            ImportWarning::ActiveSaveSet { instance, save_set }
                if instance == "test" && save_set == "slot"
        )));
    }

    #[test]
    fn rejects_unknown_source_and_unsupported_format() {
        let tmp = tempfile::tempdir().unwrap();
        let empty = tmp.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(matches!(
            inspect_source(&empty),
            Err(Error::InvalidImportSource(_))
        ));

        let archive = tmp.path().join("future.zip");
        write_zip(
            &archive,
            &[("fh2mm-data.toml", b"format = 99\nexported_at = \"\"\n")],
        );
        let target = tmp.path().join("target");
        fs::create_dir_all(&target).unwrap();
        assert!(matches!(
            import_data(&target, &archive, DataCategories::all()),
            Err(Error::UnsupportedImportFormat { version: 99, .. })
        ));
    }

    #[test]
    fn suggested_export_file_name_uses_stamp() {
        let name = export_file_name();
        assert!(name.starts_with("fh2mm-data-"));
        assert!(name.ends_with(".zip"));
    }
}
