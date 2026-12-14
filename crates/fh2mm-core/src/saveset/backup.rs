//! Dated backups of save sets.

use super::*;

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
    copy_dir_contents(&saves, &target)?;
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

    let source = set_backup_dir(data_root, instance_id, id, backup_id)?;
    let saves = set_saves(data_root, instance_id, id);
    paths::ensure_dir(&saves)?;

    let safety = if dir_is_empty(&saves)? {
        None
    } else {
        let target = unique_set_backup_dir(data_root, instance_id, id);
        copy_dir_contents(&saves, &target)?;
        Some(target)
    };

    reset_dir_contents(&saves)?;
    copy_dir_contents(&source, &saves)?;

    if instance.active_save_set.as_deref() == Some(id) {
        let game = game_saves_dir(&instance, &definition)?;
        // A link already points at the set, so writing through it again would
        // copy the files onto themselves.
        convert_legacy_link(&instance_dir(data_root, instance_id), &game)?;
        reset_dir_contents(&game)?;
        copy_dir_contents(&saves, &game)?;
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
    if !dir.is_dir() {
        return Err(Error::NotFound {
            kind: EntityKind::File,
            id: backup_id.to_string(),
        });
    }
    Ok(dir)
}

/// Removes the contents of `path` but keeps the directory itself, so a legacy
/// game junction that points at it stays valid until it is converted.
pub(super) fn reset_dir_contents(path: &Path) -> Result<()> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(Error::io(path, error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| Error::io(path, error))?;
        let child = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| Error::io(&child, error))?;
        if file_type.is_dir() {
            fs::remove_dir_all(&child).map_err(|error| Error::io(&child, error))?;
        } else {
            fs::remove_file(&child).map_err(|error| Error::io(&child, error))?;
        }
    }
    Ok(())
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
    copy_dir_contents(source, &target)?;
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
