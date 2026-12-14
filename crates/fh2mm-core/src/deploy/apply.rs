//! Applying removal and write actions to the game folder.

use super::plan::*;
use super::*;
use crate::Warning;
use crate::error::OperationError;

pub(super) fn apply_removal(
    instance: &Instance,
    instance_dir: &Path,
    entry: &Entry,
    warnings: &mut Vec<Warning>,
) -> Result<()> {
    let dest = paths::safe_join(&instance.game_dir, &entry.path)?;
    remove_file_if_exists(&dest)?;
    if let Some(backup) = &entry.backup {
        restore_backup(instance_dir, backup, &dest, warnings)?;
    }
    Ok(())
}

pub(super) fn apply_write(
    instance: &Instance,
    instance_dir: &Path,
    game: &GameDefinition,
    write: &Write,
    warnings: &mut Vec<Warning>,
) -> Result<Placement> {
    let dest = paths::safe_join(&instance.game_dir, &write.desired.path)?;

    match write.kind {
        ActionKind::Add => match &write.backup {
            Some(backup) => {
                let backup_path = paths::safe_join(&paths::backup_dir(instance_dir), backup)?;
                if backup_path.exists() {
                    warnings.push(Warning::BackupAlreadyExists {
                        backup: backup.clone(),
                    });
                    remove_file_if_exists(&dest)?;
                } else {
                    if let Some(parent) = backup_path.parent() {
                        paths::ensure_dir(parent)?;
                    }
                    move_file(&dest, &backup_path)?;
                }
            }
            None => {
                remove_file_if_exists(&dest)?;
            }
        },
        ActionKind::Update => {
            remove_file_if_exists(&dest)?;
        }
        ActionKind::Remove => {
            return Err(Error::InvalidOperation(OperationError::WriteIsRemoval));
        }
    }

    if let Some(parent) = dest.parent() {
        paths::ensure_dir(parent)?;
    }
    place_file(
        &write.desired.source,
        &dest,
        instance.deploy_method,
        &write.desired.path,
        game,
    )
}

pub(super) fn place_file(
    source: &Source,
    dest: &Path,
    method: DeployMethod,
    relative: &str,
    game: &GameDefinition,
) -> Result<Placement> {
    let source_path = match source {
        Source::Generated(content) => {
            paths::write_atomic(dest, content)?;
            return Ok(Placement::Copy);
        }
        Source::File(path) => path,
    };

    // Saves must never be hardlinked: writing the game save would corrupt the
    // mod store (and the other way around).
    if is_save_path(relative, game) || method == DeployMethod::Copy {
        copy_file(source_path, dest)?;
        return Ok(Placement::Copy);
    }

    match fs::hard_link(source_path, dest) {
        Ok(()) => Ok(Placement::Hardlink),
        Err(error) if method == DeployMethod::Hardlink => Err(Error::Hardlink {
            from: source_path.to_path_buf(),
            target: dest.to_path_buf(),
            message: error.to_string(),
        }),
        Err(_) => {
            copy_file(source_path, dest)?;
            Ok(Placement::Copy)
        }
    }
}

pub(super) fn copy_file(source: &Path, dest: &Path) -> Result<()> {
    fs::copy(source, dest).map_err(|error| Error::io(dest, error))?;
    Ok(())
}

pub(super) fn restore_backup(
    instance_dir: &Path,
    backup: &str,
    dest: &Path,
    warnings: &mut Vec<Warning>,
) -> Result<bool> {
    let backup_path = paths::safe_join(&paths::backup_dir(instance_dir), backup)?;
    if !backup_path.is_file() {
        warnings.push(Warning::OriginalBackupMissing {
            path: backup.to_string(),
        });
        return Ok(false);
    }
    move_file(&backup_path, dest)?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Manifest, pending and helpers
// ---------------------------------------------------------------------------
