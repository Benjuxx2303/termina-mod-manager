//! Save sets: game saves as an entity independent of profiles and deploys.
//!
//! Each instance keeps its saves in `savesets/<id>/saves/`, with a small
//! `saveset.toml` next to it. The game folder (`<game_dir>/www/save`) holds a
//! copy of the active set on every platform.
//!
//! Only this module changes the game save directory: `deploy`, `restore`,
//! `repair` and profile activation never touch it.

use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::clock::{now_for_export, now_for_path, now_rfc3339};
use crate::error::{EntityKind, Error, OperationError, Result};
use crate::fsutil::{copy_file_atomic, dir_is_empty, ensure_game_dir, recover_dir, replace_dir};
use crate::instance::{self, Instance};
use crate::paths;
use crate::toml_io;

const KIND: EntityKind = EntityKind::SaveSet;

const BACKUP_PREFIX: &str = "saves-";
const EXPORT_META: &str = "saveset.toml";
const EXPORT_SAVES: &str = "saves/";

/// Id reserved for the set created when the manager adopts an installation.
pub const ORIGINAL_ID: &str = "original";

/// Contents of `savesets/<id>/saveset.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSet {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub created_at: String,
}

impl SaveSet {
    /// Writes `saveset.toml` inside the given save set directory.
    pub fn write(&self, saveset_dir: &Path) -> Result<()> {
        toml_io::write(&paths::saveset_toml(saveset_dir), self)
    }
}

/// Outcome of pointing the game at a save set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivateReport {
    pub save_set: String,
    /// Dated backup taken before changing anything, if there was data to keep.
    pub backup: Option<PathBuf>,
}

/// Outcome of adopting the saves that were already in the game folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdoptReport {
    pub save_set: SaveSet,
    pub backup: Option<PathBuf>,
    /// `true` when saves found in the game folder were moved into the set.
    pub adopted_existing: bool,
}

/// Outcome of "stop managing saves".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetachReport {
    pub save_set: String,
    pub backup: Option<PathBuf>,
}

/// Outcome of exporting a save set to a `.zip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub save_set: String,
    pub path: PathBuf,
    pub files: usize,
}

/// Outcome of importing a `.zip` into a new save set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub save_set: SaveSet,
    pub files: usize,
}

/// A dated backup kept inside a save set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    pub id: String,
    pub files: usize,
}

/// Outcome of backing up the files of a save set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupReport {
    pub save_set: String,
    /// `None` when the set had no files to back up.
    pub backup: Option<PathBuf>,
    pub files: usize,
}

/// Outcome of restoring a backup into its save set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreBackupReport {
    pub save_set: String,
    pub backup: String,
    pub files: usize,
    /// Safety copy of the files that were in the set before restoring.
    pub safety: Option<PathBuf>,
}

fn instance_dir(data_root: &Path, instance_id: &str) -> PathBuf {
    paths::instance_dir(data_root, instance_id)
}

fn set_dir(data_root: &Path, instance_id: &str, id: &str) -> PathBuf {
    paths::saveset_dir(&instance_dir(data_root, instance_id), id)
}

fn set_saves(data_root: &Path, instance_id: &str, id: &str) -> PathBuf {
    paths::saveset_saves_dir(&set_dir(data_root, instance_id, id))
}

fn game_saves_dir(instance: &Instance, game: &crate::game::GameDefinition) -> Result<PathBuf> {
    game.save_path(&instance.game_dir)
}

// ---------------------------------------------------------------------------
// CRUD
// ---------------------------------------------------------------------------

/// Creates an empty save set.
pub fn create(data_root: &Path, instance_id: &str, id: &str, name: &str) -> Result<SaveSet> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    instance::load(data_root, instance_id)?;

    let dir = set_dir(data_root, instance_id, id);
    if dir.exists() {
        return Err(Error::AlreadyExists {
            kind: KIND,
            id: id.to_string(),
        });
    }

    let name = name.trim();
    let saveset = SaveSet {
        id: id.to_string(),
        name: if name.is_empty() {
            id.to_string()
        } else {
            name.to_string()
        },
        created_at: now_rfc3339(),
    };

    let result = (|| -> Result<()> {
        paths::ensure_dir(&paths::saveset_saves_dir(&dir))?;
        saveset.write(&dir)
    })();

    match result {
        Ok(()) => Ok(saveset),
        Err(err) => {
            let _ = fs::remove_dir_all(&dir);
            Err(err)
        }
    }
}

/// Clones a save set and all of its files.
pub fn clone(
    data_root: &Path,
    instance_id: &str,
    source_id: &str,
    target_id: &str,
    name: &str,
) -> Result<SaveSet> {
    paths::validate_id(instance_id)?;
    paths::validate_id(source_id)?;
    paths::validate_id(target_id)?;
    load(data_root, instance_id, source_id)?;

    if source_id == target_id {
        return Err(Error::InvalidOperation(OperationError::SameSaveSet));
    }

    let target_dir = set_dir(data_root, instance_id, target_id);
    if target_dir.exists() {
        return Err(Error::AlreadyExists {
            kind: KIND,
            id: target_id.to_string(),
        });
    }

    let source = load(data_root, instance_id, source_id)?;
    let name = name.trim();
    let cloned = SaveSet {
        id: target_id.to_string(),
        name: if name.is_empty() {
            source.name.clone()
        } else {
            name.to_string()
        },
        created_at: now_rfc3339(),
    };

    let result = (|| -> Result<()> {
        paths::ensure_dir(&target_dir)?;
        copy_dir_contents(
            &set_saves(data_root, instance_id, source_id),
            &set_saves(data_root, instance_id, target_id),
        )?;
        cloned.write(&target_dir)
    })();

    match result {
        Ok(()) => Ok(cloned),
        Err(err) => {
            let _ = fs::remove_dir_all(&target_dir);
            Err(err)
        }
    }
}

/// Changes the display name of a save set; the id stays the same.
pub fn rename(data_root: &Path, instance_id: &str, id: &str, name: &str) -> Result<SaveSet> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::InvalidName(name.to_string()));
    }
    let mut saveset = load(data_root, instance_id, id)?;
    saveset.name = name.to_string();
    saveset.write(&set_dir(data_root, instance_id, id))?;
    Ok(saveset)
}

/// Deletes a save set and its files. The active set cannot be deleted.
pub fn delete(data_root: &Path, instance_id: &str, id: &str) -> Result<()> {
    paths::validate_id(id)?;
    load(data_root, instance_id, id)?;
    recover_switch(data_root, instance_id)?;
    let instance = instance::load(data_root, instance_id)?;

    if instance.active_save_set.as_deref() == Some(id) {
        return Err(Error::ActiveSaveSet(id.to_string()));
    }

    let dir = set_dir(data_root, instance_id, id);
    fs::remove_dir_all(&dir).map_err(|source| Error::io(&dir, source))
}

/// Loads a save set by id.
pub fn load(data_root: &Path, instance_id: &str, id: &str) -> Result<SaveSet> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    instance::load(data_root, instance_id)?;

    let file = paths::saveset_toml(&set_dir(data_root, instance_id, id));
    if !file.is_file() {
        return Err(Error::NotFound {
            kind: KIND,
            id: id.to_string(),
        });
    }
    toml_io::read(&file)
}

/// Lists the save sets of an instance, sorted by id.
pub fn list(data_root: &Path, instance_id: &str) -> Result<Vec<SaveSet>> {
    paths::validate_id(instance_id)?;
    instance::load(data_root, instance_id)?;

    let dir = paths::savesets_dir(&instance_dir(data_root, instance_id));
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut sets: Vec<SaveSet> = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|source| Error::io(&dir, source))?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::io(&dir, source))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|source| Error::io(&path, source))?;
        if file_type.is_dir() && paths::saveset_toml(&path).is_file() {
            sets.push(toml_io::read(&paths::saveset_toml(&path))?);
        }
    }
    sets.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(sets)
}

/// Absolute path of the `saves/` folder of a save set.
pub fn saves_dir(data_root: &Path, instance_id: &str, id: &str) -> Result<PathBuf> {
    load(data_root, instance_id, id)?;
    Ok(set_saves(data_root, instance_id, id))
}

/// Opens the `saves/` folder of a save set in the system file manager.
pub fn open_folder(data_root: &Path, instance_id: &str, id: &str) -> Result<PathBuf> {
    let dir = saves_dir(data_root, instance_id, id)?;
    open::that(&dir).map_err(|err| Error::Open {
        path: dir.clone(),
        message: err.to_string(),
    })?;
    Ok(dir)
}

/// A profile linked to a save set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedProfile {
    pub id: String,
    pub name: String,
}

/// Who uses a save set: the owning instance, whether it is active in the game
/// and the profiles linked to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSetUsage {
    pub instance_id: String,
    pub instance_name: String,
    pub active_in_game: bool,
    pub profiles: Vec<LinkedProfile>,
    pub follow_profile_mode: bool,
}

/// Returns who uses the save set `id` of an instance.
pub fn usage(data_root: &Path, instance_id: &str, id: &str) -> Result<SaveSetUsage> {
    load(data_root, instance_id, id)?;
    let instance = instance::load(data_root, instance_id)?;
    let profiles = crate::profile::list(data_root, instance_id)?
        .into_iter()
        .filter(|profile| profile.save_set.as_deref() == Some(id))
        .map(|profile| LinkedProfile {
            id: profile.id,
            name: profile.name,
        })
        .collect();
    Ok(SaveSetUsage {
        instance_id: instance.id.clone(),
        instance_name: instance.name.clone(),
        active_in_game: instance.active_save_set.as_deref() == Some(id),
        profiles,
        follow_profile_mode: instance.profile_switch_saves
            == crate::instance::ProfileSwitchSaves::FollowProfile,
    })
}

// ---------------------------------------------------------------------------
// Adopting, activating and detaching
// ---------------------------------------------------------------------------

/// Adopts the saves already present in the game folder into a new set called
/// `name` (normally "Original"), taking a dated backup first.
pub fn adopt(data_root: &Path, instance_id: &str, name: &str) -> Result<AdoptReport> {
    let mut instance = instance::load(data_root, instance_id)?;
    if let Some(active) = &instance.active_save_set
        && load(data_root, instance_id, active).is_ok()
    {
        return Ok(AdoptReport {
            save_set: load(data_root, instance_id, active)?,
            backup: None,
            adopted_existing: false,
        });
    }

    ensure_game_dir(&instance)?;
    let definition = crate::game::load(data_root, &instance.game)?;
    if crate::steam::is_game_running_in(&instance.game_dir, &definition.exe) {
        return Err(Error::GameRunning);
    }
    recover_switch(data_root, instance_id)?;
    instance = instance::load(data_root, instance_id)?;

    let id = unique_set_id(data_root, instance_id, ORIGINAL_ID);
    let saveset = create(data_root, instance_id, &id, name)?;
    let target = set_saves(data_root, instance_id, &id);
    let game = game_saves_dir(&instance, &definition)?;

    let mut report = AdoptReport {
        save_set: saveset,
        backup: None,
        adopted_existing: false,
    };

    let instance_dir = instance_dir(data_root, instance_id);
    report.backup = convert_legacy_link(&instance_dir, &game)?;
    if game.is_dir() && !dir_is_empty(&game)? {
        // The saves that were already in the game are copied into the new set;
        // the game folder keeps them until the swap below.
        if report.backup.is_none() {
            report.backup = backup_saves(&instance_dir, &game)?;
        }
        copy_dir_contents(&game, &target)?;
        report.adopted_existing = true;
    }

    recover_dir(&game)?;
    replace_dir(&game, |staging| copy_dir_contents(&target, staging))?;

    instance.active_save_set = Some(id);
    instance::save(data_root, &instance)?;

    tracing::info!(
        instance = instance_id,
        save_set = report.save_set.id,
        adopted_existing = report.adopted_existing,
        "game saves adopted"
    );
    Ok(report)
}

/// Points the game save directory at `id`, backing up first.
pub fn activate(data_root: &Path, instance_id: &str, id: &str) -> Result<ActivateReport> {
    let mut instance = instance::load(data_root, instance_id)?;
    load(data_root, instance_id, id)?;
    ensure_game_dir(&instance)?;
    let definition = crate::game::load(data_root, &instance.game)?;
    if crate::steam::is_game_running_in(&instance.game_dir, &definition.exe) {
        return Err(Error::GameRunning);
    }
    // Finish any switch left half done by an earlier interruption first.
    recover_switch(data_root, instance_id)?;
    instance = instance::load(data_root, instance_id)?;

    let target = set_saves(data_root, instance_id, id);
    paths::ensure_dir(&target)?;
    let game = game_saves_dir(&instance, &definition)?;

    let mut report = ActivateReport {
        save_set: id.to_string(),
        backup: None,
    };

    let instance_dir = instance_dir(data_root, instance_id);
    report.backup = convert_legacy_link(&instance_dir, &game)?;
    let sync_into = if game.is_dir() && !dir_is_empty(&game)? {
        let Some(active) = instance.active_save_set.clone() else {
            return Err(Error::SavesNotAdopted);
        };
        if report.backup.is_none() {
            report.backup = backup_saves(&instance_dir, &game)?;
        }
        Some(active)
    } else {
        None
    };

    let journal = SwitchJournal {
        version: JOURNAL_VERSION,
        to: id.to_string(),
        sync_into: sync_into.clone(),
        phase: if sync_into.is_some() {
            PHASE_SYNC
        } else {
            PHASE_SWAP
        },
    };
    write_journal(data_root, instance_id, &journal)?;
    run_switch(data_root, instance_id, &journal)?;

    tracing::info!(instance = instance_id, save_set = id, "save set activated");
    Ok(report)
}

/// Stops managing the saves: copies the active set into the game folder as a
/// plain directory and clears `active_save_set`.
pub fn detach(data_root: &Path, instance_id: &str) -> Result<DetachReport> {
    let mut instance = instance::load(data_root, instance_id)?;
    ensure_game_dir(&instance)?;
    let definition = crate::game::load(data_root, &instance.game)?;
    if crate::steam::is_game_running_in(&instance.game_dir, &definition.exe) {
        return Err(Error::GameRunning);
    }
    recover_switch(data_root, instance_id)?;
    instance = instance::load(data_root, instance_id)?;

    let Some(active) = instance.active_save_set.clone() else {
        return Err(Error::SavesNotAdopted);
    };
    let target = set_saves(data_root, instance_id, &active);
    if !target.is_dir() {
        return Err(Error::NotFound {
            kind: KIND,
            id: active,
        });
    }

    let game = game_saves_dir(&instance, &definition)?;
    let instance_dir = instance_dir(data_root, instance_id);
    let mut report = DetachReport {
        save_set: active.clone(),
        backup: convert_legacy_link(&instance_dir, &game)?,
    };

    // Leave an exact copy of the active set in the game folder.
    if game.is_dir() && !dir_is_empty(&game)? && report.backup.is_none() {
        report.backup = backup_saves(&instance_dir, &game)?;
    }
    recover_dir(&game)?;
    replace_dir(&game, |staging| copy_dir_contents(&target, staging))?;

    instance.active_save_set = None;
    instance::save(data_root, &instance)?;
    tracing::info!(instance = instance_id, save_set = active, "saves detached");
    Ok(report)
}

/// Completes a save-set switch left unfinished by an earlier interruption.
pub fn recover_pending(data_root: &Path, instance_id: &str) -> Result<()> {
    recover_switch(data_root, instance_id)
}

/// `true` when a save-set switch journal is pending for the instance.
pub fn has_pending_switch(data_root: &Path, instance_id: &str) -> bool {
    link::has_journal(data_root, instance_id)
}

/// Copies the active save set into the current game folder, backing up any
/// saves already there. Used after the game folder of an instance changes.
pub fn resync_active_to_game(data_root: &Path, instance_id: &str) -> Result<Option<PathBuf>> {
    let instance = instance::load(data_root, instance_id)?;
    let Some(active) = instance.active_save_set.clone() else {
        return Ok(None);
    };
    load(data_root, instance_id, &active)?;
    ensure_game_dir(&instance)?;
    let definition = crate::game::load(data_root, &instance.game)?;
    let game = game_saves_dir(&instance, &definition)?;
    let dir = instance_dir(data_root, instance_id);
    let mut backup = convert_legacy_link(&dir, &game)?;
    if game.is_dir() && !dir_is_empty(&game)? && backup.is_none() {
        backup = backup_saves(&dir, &game)?;
    }
    let target = set_saves(data_root, instance_id, &active);
    recover_dir(&game)?;
    replace_dir(&game, |staging| copy_dir_contents(&target, staging))?;
    tracing::info!(
        instance = instance_id,
        save_set = active,
        "game folder synced with active save set"
    );
    Ok(backup)
}

fn unique_set_id(data_root: &Path, instance_id: &str, base: &str) -> String {
    let dir = paths::savesets_dir(&instance_dir(data_root, instance_id));
    paths::unique_name(&dir, base, "")
}

// ---------------------------------------------------------------------------
// Export and import
// ---------------------------------------------------------------------------

/// Suggested file name for exporting a set, e.g.
/// `fear-hunger-2-termina-predeterminado-mi-partida-20261204_1644.zip`.
///
/// Each name is lowercased and any run of characters Windows does not accept
/// in file names (which includes spaces) becomes a single hyphen. Empty parts
/// are skipped. The stamp is the local time.
pub(crate) fn copy_dir_contents(source: &Path, destination: &Path) -> Result<()> {
    paths::ensure_dir(destination)?;

    let entries = fs::read_dir(source).map_err(|error| Error::io(source, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| Error::io(source, error))?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type().map_err(|error| Error::io(&from, error))?;

        if file_type.is_dir() {
            copy_dir_contents(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|error| Error::io(&to, error))?;
        }
    }
    Ok(())
}

/// Copies every entry of `source` into `destination`, overwriting files with
/// the same name and keeping the ones already there. Individual files are
/// replaced atomically, so an interruption never leaves a truncated file or
/// an empty folder behind.
fn merge_dir_contents(source: &Path, destination: &Path) -> Result<()> {
    paths::ensure_dir(destination)?;

    let entries = fs::read_dir(source).map_err(|error| Error::io(source, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| Error::io(source, error))?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type().map_err(|error| Error::io(&from, error))?;

        if file_type.is_dir() {
            merge_dir_contents(&from, &to)?;
        } else {
            copy_file_atomic(&from, &to)?;
        }
    }
    Ok(())
}

mod backup;
mod export;
mod link;

pub use backup::{backup, backups, restore_backup};
pub use export::{export, export_file_name, import};

use backup::backup_saves;
use link::{
    JOURNAL_VERSION, PHASE_SWAP, PHASE_SYNC, SwitchJournal, convert_legacy_link, recover_switch,
    run_switch, write_journal,
};

#[cfg(test)]
mod tests;
