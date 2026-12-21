//! Copy strategy for the game save folder, its switch journal and conversion
//! of legacy junctions.

use serde::{Deserialize, Serialize};

use super::*;
use crate::fsutil::{recover_dir, replace_dir};

/// Version of the switch journal format.
pub(super) const JOURNAL_VERSION: u32 = 1;
/// Phase 1: the game folder still has to be copied into `sync_into`.
pub(super) const PHASE_SYNC: u8 = 1;
/// Phase 2: the game folder has to be replaced with a copy of `to`.
pub(super) const PHASE_SWAP: u8 = 2;

const JOURNAL_FILE: &str = ".switch.json";

/// Intent record of a save-set switch, kept in `savesets/.switch.json` until
/// the switch completes so an interruption can be resumed safely.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct SwitchJournal {
    pub(super) version: u32,
    /// Set that becomes active when the switch completes.
    pub(super) to: String,
    /// Set that receives the current game folder contents before the swap;
    /// `None` when the game folder is replaced without syncing it back.
    pub(super) sync_into: Option<String>,
    pub(super) phase: u8,
}

fn journal_path(data_root: &Path, instance_id: &str) -> PathBuf {
    paths::savesets_dir(&instance_dir(data_root, instance_id)).join(JOURNAL_FILE)
}

fn load_journal(data_root: &Path, instance_id: &str) -> Result<Option<SwitchJournal>> {
    let file = journal_path(data_root, instance_id);
    if !file.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&file).map_err(|error| Error::io(&file, error))?;
    let journal = serde_json::from_slice(&bytes).map_err(|source| Error::JsonDeserialize {
        path: file.clone(),
        source,
    })?;
    Ok(Some(journal))
}

pub(super) fn write_journal(
    data_root: &Path,
    instance_id: &str,
    journal: &SwitchJournal,
) -> Result<()> {
    let file = journal_path(data_root, instance_id);
    if let Some(parent) = file.parent() {
        paths::ensure_dir(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(journal).map_err(|source| Error::JsonSerialize {
        path: file.clone(),
        source,
    })?;
    paths::write_atomic(&file, &bytes)
}

fn remove_journal(data_root: &Path, instance_id: &str) -> Result<()> {
    let file = journal_path(data_root, instance_id);
    match fs::remove_file(&file) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::io(&file, error)),
    }
}

/// `true` when a switch journal is waiting to be replayed.
pub(super) fn has_journal(data_root: &Path, instance_id: &str) -> bool {
    journal_path(data_root, instance_id).is_file()
}

/// Completes a switch left unfinished by an earlier interruption.
pub(super) fn recover_switch(data_root: &Path, instance_id: &str) -> Result<()> {
    let Some(journal) = load_journal(data_root, instance_id)? else {
        return Ok(());
    };
    run_switch(data_root, instance_id, &journal)
}

/// Completes a switch following its journal. Every phase can be repeated
/// safely: phase 1 copies the game folder into the previous set without
/// deleting anything, phase 2 swaps the game folder for a copy of `to`.
pub(super) fn run_switch(
    data_root: &Path,
    instance_id: &str,
    journal: &SwitchJournal,
) -> Result<()> {
    if journal.version != JOURNAL_VERSION
        || journal.phase > PHASE_SWAP
        || journal.phase < PHASE_SYNC
    {
        return Err(Error::InvalidOperation(OperationError::InvalidSwitchState));
    }
    paths::validate_id(&journal.to)?;
    if let Some(from) = &journal.sync_into {
        paths::validate_id(from)?;
    }

    let mut instance = instance::load(data_root, instance_id)?;
    let definition = crate::game::load(data_root, &instance.game)?;
    let game = game_saves_dir(&instance, &definition)?;
    let target = set_saves(data_root, instance_id, &journal.to);
    let mut journal = journal.clone();

    if journal.phase == PHASE_SYNC {
        if let Some(from) = journal.sync_into.clone()
            && game.is_dir()
        {
            let active_saves = set_saves(data_root, instance_id, &from);
            paths::ensure_dir(&active_saves)?;
            merge_dir_contents(&game, &active_saves)?;
        }
        journal.phase = PHASE_SWAP;
        write_journal(data_root, instance_id, &journal)?;
    }

    recover_dir(&game)?;
    recover_dir(&target)?;
    replace_dir(&game, |staging| copy_dir_contents(&target, staging))?;

    if instance.active_save_set.as_deref() != Some(journal.to.as_str()) {
        instance.active_save_set = Some(journal.to.clone());
        instance::save(data_root, &instance)?;
    }
    remove_journal(data_root, instance_id)?;
    Ok(())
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
