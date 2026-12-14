//! Copy strategy for the game save folder and conversion of legacy junctions.

use super::*;
#[cfg(windows)]
use crate::error::OperationError;

/// Copies `target` into the game save folder. Whatever the game wrote since
/// the last switch is moved back into the active set first.
pub(super) fn switch_copy(
    data_root: &Path,
    instance_id: &str,
    instance: &Instance,
    game: &Path,
    target: &Path,
    report: &mut ActivateReport,
) -> Result<()> {
    let instance_dir = instance_dir(data_root, instance_id);
    report.backup = convert_legacy_link(&instance_dir, game)?;

    if game.is_dir() && !dir_is_empty(game)? {
        let Some(active) = instance.active_save_set.as_deref() else {
            return Err(Error::SavesNotAdopted);
        };
        if report.backup.is_none() {
            report.backup = backup_saves(&instance_dir, game)?;
        }
        let active_saves = set_saves(data_root, instance_id, active);
        paths::ensure_dir(&active_saves)?;
        move_contents(game, &active_saves)?;
    }

    copy_dir_contents(target, game)
}

/// Converts a game folder that is still a junction from an older version into
/// a real directory. The link has to go before any copy, because writing
/// through it would copy the set's files onto themselves.
///
/// The target must live inside the `savesets/` folder of this instance; any
/// other link is reported as [`OperationError::UnexpectedSaveLink`] instead of
/// being flattened. Returns the dated backup taken before removing the link.
pub(super) fn convert_legacy_link(instance_dir: &Path, game: &Path) -> Result<Option<PathBuf>> {
    #[cfg(windows)]
    {
        if legacy_link_target(instance_dir, game)?.is_none() {
            return Ok(None);
        }
        let backup = backup_saves(instance_dir, game)?;
        // On Windows `remove_dir` deletes the junction itself, not its target.
        fs::remove_dir(game).map_err(|source| Error::io(game, source))?;
        tracing::info!(link = %game.display(), "legacy save link converted");
        Ok(backup)
    }
    #[cfg(not(windows))]
    {
        let _ = (instance_dir, game);
        Ok(None)
    }
}

/// Returns the target of a link found at `path` after checking that it belongs
/// to this instance. `None` when `path` does not exist or is not a link.
#[cfg(windows)]
fn legacy_link_target(instance_dir: &Path, path: &Path) -> Result<Option<PathBuf>> {
    use std::io;
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(path, error)),
    };
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        return Ok(None);
    }

    let target = fs::read_link(path).map_err(|source| Error::io(path, source))?;
    if !paths::is_within(&paths::savesets_dir(instance_dir), &target) {
        return Err(Error::InvalidOperation(
            OperationError::UnexpectedSaveLink {
                path: path.display().to_string(),
                target: target.display().to_string(),
            },
        ));
    }
    Ok(Some(target))
}
