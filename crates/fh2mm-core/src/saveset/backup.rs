//! Dated backups of save sets.

use super::link::{
    JOURNAL_VERSION, PHASE_SWAP, SwitchJournal, recover_switch, run_switch, write_journal,
};
use super::*;
use crate::fsutil::{recover_dir, replace_dir};

/// Copies the files of save set `id` into a dated folder inside its
/// `backups/` directory. Returns an empty report when the set has no files.
pub fn backup(data_root: &Path, instance_id: &str, id: &str) -> Result<BackupReport> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    let set = load(data_root, instance_id, id)?;
    let saves = set_saves(data_root, instance_id, id);
    let mut report = BackupReport {
        save_set: set.id,
        backup: None,
        files: 0,
    };

    if !saves.is_dir() || dir_is_empty(&saves)? {
        return Ok(report);
    }

    let target = unique_set_backup_dir(data_root, instance_id, id);
    copy_dir_staged(&saves, &target)?;
    report.files = count_files(&target)?;
    report.backup = Some(target);
    tracing::info!(instance = instance_id, save_set = id, "save set backed up");
    Ok(report)
}

/// Lists the dated backups of save set `id`, newest first.
pub fn backups(data_root: &Path, instance_id: &str, id: &str) -> Result<Vec<BackupInfo>> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    load(data_root, instance_id, id)?;

    let dir = set_backups_dir(data_root, instance_id, id);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut items = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|error| Error::io(&dir, error))? {
        let entry = entry.map_err(|error| Error::io(&dir, error))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        // Hidden entries are copies still being built or left over.
        if name.starts_with('.') {
            continue;
        }
        items.push(BackupInfo {
            id: name.to_string(),
            files: count_files(&path)?,
        });
    }
    items.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(items)
}

/// Replaces the files of save set `id` with one of its dated backups.
///
/// The current files are backed up first. When the set is active, the game
/// folder is synced as well.
pub fn restore_backup(
    data_root: &Path,
    instance_id: &str,
    id: &str,
    backup_id: &str,
) -> Result<RestoreBackupReport> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    load(data_root, instance_id, id)?;
    let instance = instance::load(data_root, instance_id)?;
    let definition = crate::game::load(data_root, &instance.game)?;
    if crate::steam::is_game_running_in(&instance.game_dir, &definition.exe) {
        return Err(Error::GameRunning);
    }
    recover_switch(data_root, instance_id)?;
    let instance = instance::load(data_root, instance_id)?;

    let source = set_backup_dir(data_root, instance_id, id, backup_id)?;
    let saves = set_saves(data_root, instance_id, id);
    paths::ensure_dir(&saves)?;
    recover_dir(&saves)?;

    let safety = if dir_is_empty(&saves)? {
        None
    } else {
        let target = unique_set_backup_dir(data_root, instance_id, id);
        copy_dir_staged(&saves, &target)?;
        Some(target)
    };

    replace_dir(&saves, |staging| copy_dir_contents(&source, staging))?;

    if instance.active_save_set.as_deref() == Some(id) {
        let game = game_saves_dir(&instance, &definition)?;
        // A link already points at the set, so writing through it again would
        // copy the files onto themselves.
        convert_legacy_link(&instance_dir(data_root, instance_id), &game)?;
        // The set is already replaced: the journal only replays the game
        // folder swap, so an interruption never syncs the old game saves back
        // over the restored backup.
        let journal = SwitchJournal {
            version: JOURNAL_VERSION,
            to: id.to_string(),
            sync_into: None,
            phase: PHASE_SWAP,
        };
        write_journal(data_root, instance_id, &journal)?;
        run_switch(data_root, instance_id, &journal)?;
    }

    let files = count_files(&saves)?;
    tracing::info!(
        instance = instance_id,
        save_set = id,
        backup = backup_id,
        "save set restored from backup"
    );
    Ok(RestoreBackupReport {
        save_set: id.to_string(),
        backup: backup_id.to_string(),
        files,
        safety,
    })
}

pub(super) fn set_backups_dir(data_root: &Path, instance_id: &str, id: &str) -> PathBuf {
    set_dir(data_root, instance_id, id).join("backups")
}

pub(super) fn unique_set_backup_dir(data_root: &Path, instance_id: &str, id: &str) -> PathBuf {
    let dir = set_backups_dir(data_root, instance_id, id);
    let name = paths::unique_name(&dir, &now_for_path(), "");
    dir.join(name)
}

pub(super) fn set_backup_dir(
    data_root: &Path,
    instance_id: &str,
    id: &str,
    backup_id: &str,
) -> Result<PathBuf> {
    let base = set_backups_dir(data_root, instance_id, id);
    let dir = paths::safe_join(&base, backup_id)?;
    if backup_id.starts_with('.') || !dir.is_dir() {
        return Err(Error::NotFound {
            kind: EntityKind::File,
            id: backup_id.to_string(),
        });
    }
    Ok(dir)
}

/// Copies `source` into a new directory `target`, building the copy in a
/// hidden `.partial-<name>` sibling and renaming it when complete so an
/// interrupted copy is never listed as a valid backup.
pub(super) fn copy_dir_staged(source: &Path, target: &Path) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| Error::InvalidPath(target.to_path_buf()))?;
    paths::ensure_dir(parent)?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::InvalidPath(target.to_path_buf()))?;
    let staging = parent.join(format!(".partial-{name}"));
    reset_dir(&staging)?;
    let result = (|| -> Result<()> {
        copy_dir_contents(source, &staging)?;
        fs::rename(&staging, target).map_err(|error| Error::io(target, error))
    })();
    if result.is_err() {
        let _ = reset_dir(&staging);
    }
    result
}

pub(super) fn count_files(path: &Path) -> Result<usize> {
    let mut total = 0;
    for entry in fs::read_dir(path).map_err(|error| Error::io(path, error))? {
        let entry = entry.map_err(|error| Error::io(path, error))?;
        let child = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| Error::io(&child, error))?;
        if file_type.is_dir() {
            total += count_files(&child)?;
        } else {
            total += 1;
        }
    }
    Ok(total)
}

pub(super) fn backup_saves(instance_dir: &Path, source: &Path) -> Result<Option<PathBuf>> {
    if !source.is_dir() || dir_is_empty(source)? {
        return Ok(None);
    }
    let target = unique_backup_dir(instance_dir);
    copy_dir_staged(source, &target)?;
    Ok(Some(target))
}

pub(super) fn unique_backup_dir(instance_dir: &Path) -> PathBuf {
    let dir = paths::backup_dir(instance_dir);
    let name = paths::unique_name(&dir, &format!("{BACKUP_PREFIX}{}", now_for_path()), "");
    dir.join(name)
}

/// Removes a directory and its contents, treating a missing path as success.
pub(super) fn reset_dir(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::io(path, error)),
    }
}
