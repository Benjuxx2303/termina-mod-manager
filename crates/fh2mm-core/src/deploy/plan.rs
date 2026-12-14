//! Desired state, conflict resolution and the deploy plan.

use super::state::*;
use super::*;
use crate::Warning;
use crate::error::OperationError;
use crate::fsutil::hardlink_count;

#[derive(Debug, Clone)]
pub(super) enum Source {
    /// File inside the mod's store.
    File(PathBuf),
    /// Content produced by an adapter.
    Generated(Vec<u8>),
}

#[derive(Debug, Clone)]
pub(super) struct DesiredFile {
    pub(super) path: String,
    pub(super) mod_id: String,
    pub(super) source: Source,
    pub(super) hash: String,
}

#[derive(Debug, Default)]
pub(super) struct DesiredState {
    /// Key is the lowercased relative path; the last enabled mod wins.
    pub(super) files: BTreeMap<String, DesiredFile>,
    pub(super) conflicts: Vec<Conflict>,
    pub(super) warnings: Vec<Warning>,
    pub(super) adapter_state: adapters::AdapterState,
}

pub(super) fn desired_state(
    instance: &Instance,
    instance_dir: &Path,
    library_dir: &Path,
    game: &GameDefinition,
    profile: &Profile,
) -> Result<DesiredState> {
    let mut state = DesiredState::default();
    let mut contributors: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();

    let mut enabled_mods = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled) {
        enabled_mods.push(modpack::load(library_dir, &entry.id)?);
    }

    let base_override = original_plugins_backup(instance_dir, game)?;
    let adapter_output = adapters::prepare(
        instance_dir,
        library_dir,
        &instance.game_dir,
        game,
        &enabled_mods,
        base_override.as_deref(),
    )?;

    for installed in &enabled_mods {
        let files_dir = paths::mod_files_dir(&paths::mod_dir(library_dir, &installed.id));
        for file in &installed.files {
            let target = adapters::target_path(installed.kind, &file.path, game);
            if adapters::is_plugins_js(&target, game) {
                continue;
            }
            if is_save_path(&target, game) {
                // Saves belong to save sets; deploy never writes there.
                state.warnings.push(Warning::SaveFolderSkipped { target });
                continue;
            }
            let source = paths::safe_join(&files_dir, &file.path)?;
            if !source.is_file() {
                return Err(Error::ModFileMissing(source));
            }
            let key = target.to_lowercase();
            contributors
                .entry(key.clone())
                .or_default()
                .push((installed.id.clone(), target.clone()));
            state.files.insert(
                key,
                DesiredFile {
                    path: target,
                    mod_id: installed.id.clone(),
                    source: Source::File(source),
                    hash: file.hash.clone(),
                },
            );
        }
    }

    for generated in adapter_output.files {
        state.files.insert(
            generated.path.to_lowercase(),
            DesiredFile {
                path: generated.path,
                mod_id: adapters::MOD_ID.to_string(),
                source: Source::Generated(generated.content),
                hash: generated.hash,
            },
        );
    }
    state.warnings.extend(adapter_output.warnings);
    state.adapter_state = adapter_output.state;

    for list in contributors.values() {
        // Collapse repeated entries of the same mod, keeping the last one.
        let mut mods: Vec<(&str, &str)> = Vec::new();
        for (mod_id, path) in list {
            match mods.iter_mut().find(|(id, _)| *id == mod_id.as_str()) {
                Some(existing) => existing.1 = path,
                None => mods.push((mod_id, path)),
            }
        }
        if mods.len() < 2 {
            continue;
        }
        let (winner_id, winner_path) = mods[mods.len() - 1];
        state.conflicts.push(Conflict {
            path: winner_path.to_string(),
            winner: winner_id.to_string(),
            losers: mods[..mods.len() - 1]
                .iter()
                .map(|(id, _)| (*id).to_string())
                .collect(),
            managed: is_managed(winner_path, game),
        });
    }

    Ok(state)
}

/// Backup of the original `plugins.js` when a previous deployment replaced it.
pub(super) fn original_plugins_backup(
    instance_dir: &Path,
    game: &GameDefinition,
) -> Result<Option<PathBuf>> {
    let Some(manifest) = load_manifest(instance_dir)? else {
        return Ok(None);
    };
    let plugins_js = game.plugins_js();
    let Some(entry) = manifest
        .entries
        .iter()
        .find(|entry| entry.path.eq_ignore_ascii_case(&plugins_js))
    else {
        return Ok(None);
    };
    match &entry.backup {
        Some(backup) => Ok(Some(paths::safe_join(
            &paths::backup_dir(instance_dir),
            backup,
        )?)),
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Planning
// ---------------------------------------------------------------------------

pub(super) struct Plan {
    pub(super) removals: Vec<Entry>,
    pub(super) writes: Vec<Write>,
    pub(super) warnings: Vec<Warning>,
}

pub(super) struct Write {
    pub(super) kind: ActionKind,
    pub(super) desired: DesiredFile,
    pub(super) backup: Option<String>,
}

pub(super) fn compute_plan(
    instance: &Instance,
    instance_dir: &Path,
    desired: &DesiredState,
) -> Result<Plan> {
    let manifest = load_manifest(instance_dir)?.unwrap_or_else(empty_manifest);
    let mut plan = Plan {
        removals: Vec::new(),
        writes: Vec::new(),
        warnings: verify_entries(instance, &manifest.entries)?,
    };
    let current: BTreeMap<String, Entry> = manifest
        .entries
        .into_iter()
        .map(|entry| (entry.path.to_lowercase(), entry))
        .collect();

    for (key, file) in &desired.files {
        match current.get(key) {
            Some(entry) => {
                let same = entry.mod_id == file.mod_id && entry.hash == file.hash;
                let dest = paths::safe_join(&instance.game_dir, &file.path)?;
                let intact = same && matches!(hash_file(&dest)?, Some(hash) if hash == entry.hash);
                if !intact {
                    plan.writes.push(Write {
                        kind: ActionKind::Update,
                        desired: file.clone(),
                        backup: entry.backup.clone(),
                    });
                }
            }
            None => {
                let dest = paths::safe_join(&instance.game_dir, &file.path)?;
                let backup = match fs::symlink_metadata(&dest) {
                    Ok(metadata) if metadata.is_dir() => {
                        return Err(Error::InvalidOperation(
                            OperationError::DirectoryWhereFileExpected {
                                path: dest.display().to_string(),
                            },
                        ));
                    }
                    Ok(_) => Some(file.path.clone()),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                    Err(error) => return Err(Error::io(&dest, error)),
                };
                plan.writes.push(Write {
                    kind: ActionKind::Add,
                    desired: file.clone(),
                    backup,
                });
            }
        }
    }

    for (key, entry) in current {
        if !desired.files.contains_key(&key) {
            plan.removals.push(entry);
        }
    }

    reject_foreign_deployment(instance, &plan.writes)?;
    Ok(plan)
}

/// Rejects a deploy whose new destinations already look like another
/// deployment.
///
/// A destination that is about to be moved to `state/backup/` must be an
/// original game file. If it has several hard links or every existing
/// destination already matches its mod, the game was probably deployed by
/// another copy of the manager and its files must not be saved as originals.
fn reject_foreign_deployment(instance: &Instance, writes: &[Write]) -> Result<()> {
    let mut compared = 0usize;
    let mut all_equal = true;
    let mut first_compared = None;

    for write in writes {
        if !matches!(write.kind, ActionKind::Add) || write.backup.is_none() {
            continue;
        }
        let dest = paths::safe_join(&instance.game_dir, &write.desired.path)?;
        if hardlink_count(&dest)? > 1 {
            return Err(Error::InvalidOperation(
                OperationError::GameFileHardlinked {
                    path: write.desired.path.clone(),
                },
            ));
        }
        if matches!(&write.desired.source, Source::File(_)) && dest.is_file() {
            compared += 1;
            if first_compared.is_none() {
                first_compared = Some(write.desired.path.clone());
            }
            if all_equal {
                all_equal = matches!(hash_file(&dest)?, Some(hash) if hash == write.desired.hash);
            }
        }
    }

    if compared > 0
        && all_equal
        && let Some(path) = first_compared
    {
        return Err(Error::InvalidOperation(
            OperationError::GameFilesAlreadyModded { path },
        ));
    }
    Ok(())
}

pub(super) fn build_actions(
    plan: &Plan,
    method: DeployMethod,
    game: &GameDefinition,
) -> Vec<Action> {
    let mut actions: Vec<Action> = plan
        .writes
        .iter()
        .map(|write| Action {
            kind: write.kind,
            path: write.desired.path.clone(),
            mod_id: write.desired.mod_id.clone(),
            method: Some(predicted_method(method, &write.desired, game)),
            backup: write.backup.clone(),
        })
        .collect();
    actions.extend(plan.removals.iter().map(|entry| Action {
        kind: ActionKind::Remove,
        path: entry.path.clone(),
        mod_id: entry.mod_id.clone(),
        method: None,
        backup: entry.backup.clone(),
    }));
    actions.sort_by_key(|action| action.path.to_lowercase());
    actions
}

pub(super) fn predicted_method(
    method: DeployMethod,
    file: &DesiredFile,
    game: &GameDefinition,
) -> Placement {
    if matches!(file.source, Source::Generated(_))
        || is_save_path(&file.path, game)
        || method == DeployMethod::Copy
    {
        Placement::Copy
    } else {
        Placement::Hardlink
    }
}

// ---------------------------------------------------------------------------
// Applying
// ---------------------------------------------------------------------------
