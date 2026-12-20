//! Deploy engine: plan, apply, restore, repair and conflict detection.
//!
//! Deploying brings `game_dir` to the state described by the active profile
//! without destroying anything: original game files are moved to
//! `state/backup/`, restored on removal, and every managed path is recorded in
//! `state/deployed.json`. The plan is written to `state/pending.json` before
//! touching the game folder so an interrupted run can be undone with `repair`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Warning;
use crate::adapters;
use crate::clock::now_rfc3339;
use crate::error::{Error, OperationError, Result};
use crate::fsutil::{ensure_game_dir, move_file};
use crate::game::GameDefinition;
use crate::instance::{self, DeployMethod, Instance};
use crate::modpack;
use crate::paths;
use crate::profile::{self, Profile};

const MANIFEST_VERSION: u32 = 1;

/// How a file was actually placed inside `game_dir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    Hardlink,
    Copy,
}

/// One managed path in `state/deployed.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    #[serde(rename = "mod")]
    pub mod_id: String,
    pub method: Placement,
    pub hash: String,
    /// Relative path of the original game file in `state/backup/`, if any.
    pub backup: Option<String>,
}

/// Contents of `state/deployed.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub profile: String,
    pub deployed_at: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// Plan of a deployment in progress, stored in `state/pending.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pending {
    version: u32,
    profile: String,
    started_at: String,
    /// Manifest before applying, used by `repair` to find managed files.
    previous: Vec<Entry>,
    /// What the deployment was about to place.
    target: Vec<PendingTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PendingTarget {
    path: String,
    #[serde(rename = "mod")]
    mod_id: String,
    hash: String,
    backup: Option<String>,
}

/// Two or more enabled mods providing the same path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    /// Last enabled mod, which wins.
    pub winner: String,
    pub losers: Vec<String>,
    /// `true` for files several mods need to edit together (phase 6).
    pub managed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Add,
    Update,
    Remove,
}

/// One change in a deployment plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub kind: ActionKind,
    pub path: String,
    pub mod_id: String,
    /// Predicted (dry run) or actual placement; `None` for removals.
    pub method: Option<Placement>,
    pub backup: Option<String>,
}

/// Options for [`deploy`].
#[derive(Debug, Clone, Default)]
pub struct DeployOptions {
    /// Compute the plan without touching `game_dir` or the state files.
    pub dry_run: bool,
}

/// Result of [`deploy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployReport {
    pub dry_run: bool,
    pub profile: String,
    pub actions: Vec<Action>,
    pub conflicts: Vec<Conflict>,
    pub warnings: Vec<Warning>,
}

/// Result of [`restore`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub removed: Vec<String>,
    pub restored: Vec<String>,
    pub warnings: Vec<Warning>,
}

/// Files [`restore`] would remove and original files it would bring back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestorePlan {
    pub removed: Vec<String>,
    pub restored: Vec<String>,
    pub warnings: Vec<Warning>,
}

/// Result of [`repair`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepairReport {
    pub had_pending: bool,
    pub removed: Vec<String>,
    pub restored: Vec<String>,
    pub warnings: Vec<Warning>,
}

/// Summary of the current deployment shown by [`status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployedSummary {
    pub profile: String,
    pub deployed_at: String,
    pub entries: usize,
}

/// Result of [`status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub profile: String,
    pub pending: bool,
    pub deployed: Option<DeployedSummary>,
    pub conflicts: Vec<Conflict>,
    pub warnings: Vec<Warning>,
}

// ---------------------------------------------------------------------------
// Public operations
// ---------------------------------------------------------------------------

/// Brings `game_dir` to the state described by the instance's active profile.
pub fn deploy(
    data_root: &Path,
    instance_id: &str,
    options: &DeployOptions,
) -> Result<DeployReport> {
    let (instance, instance_dir, library_dir, game) = load_context(data_root, instance_id)?;
    ensure_game_dir(&instance)?;
    if !options.dry_run && crate::steam::is_game_running_in(&instance.game_dir, &game.exe) {
        return Err(Error::GameRunning);
    }
    if !options.dry_run && pending_exists(&instance_dir) {
        return Err(Error::PendingDeployment);
    }

    let profile = load_active_profile(data_root, instance_id, &instance)?;
    let desired = desired_state(&instance, &instance_dir, &library_dir, &game, &profile)?;
    let plan = compute_plan(&instance, &instance_dir, &desired)?;

    let mut warnings = desired.warnings.clone();
    warnings.extend(plan.warnings.iter().cloned());
    let mut report = DeployReport {
        dry_run: options.dry_run,
        profile: profile.id.clone(),
        actions: build_actions(&plan, instance.deploy_method, &game),
        conflicts: desired.conflicts.clone(),
        warnings,
    };

    if options.dry_run {
        return Ok(report);
    }
    if plan.writes.is_empty() && plan.removals.is_empty() {
        adapters::save_state(&instance_dir, &desired.adapter_state)?;
        return Ok(report);
    }

    let previous = load_manifest(&instance_dir)?.unwrap_or(empty_manifest());
    let pending = Pending {
        version: MANIFEST_VERSION,
        profile: profile.id.clone(),
        started_at: now_rfc3339(),
        target: build_pending_targets(&desired, &plan, &previous),
        previous: previous.entries.clone(),
    };
    write_pending(&instance_dir, &pending)?;

    let mut warnings = Vec::new();
    for entry in &plan.removals {
        apply_removal(&instance, &instance_dir, entry, &mut warnings)?;
    }

    let mut actual_methods: HashMap<String, Placement> = HashMap::new();
    for write in &plan.writes {
        let placement = apply_write(&instance, &instance_dir, &game, write, &mut warnings)?;
        actual_methods.insert(write.desired.path.to_lowercase(), placement);
    }
    report.warnings.extend(warnings);

    for action in &mut report.actions {
        if matches!(action.kind, ActionKind::Add | ActionKind::Update)
            && let Some(placement) = actual_methods.get(&action.path.to_lowercase())
        {
            action.method = Some(*placement);
        }
    }

    adapters::save_state(&instance_dir, &desired.adapter_state)?;
    let entries = build_manifest_entries(&desired, &plan, &previous, &actual_methods)?;
    let manifest = Manifest {
        version: MANIFEST_VERSION,
        profile: profile.id,
        deployed_at: now_rfc3339(),
        entries,
    };
    write_manifest(&instance_dir, &manifest)?;
    remove_state_file(&paths::pending_file(&instance_dir))?;

    tracing::info!(
        instance = instance_id,
        profile = report.profile,
        writes = plan.writes.len(),
        removals = plan.removals.len(),
        "profile deployed"
    );
    Ok(report)
}

/// Removes every deployed file and puts the original game files back.
pub fn restore(data_root: &Path, instance_id: &str) -> Result<RestoreReport> {
    let (instance, instance_dir, _library_dir, game) = load_context(data_root, instance_id)?;
    ensure_game_dir(&instance)?;
    if crate::steam::is_game_running_in(&instance.game_dir, &game.exe) {
        return Err(Error::GameRunning);
    }
    if pending_exists(&instance_dir) {
        return Err(Error::PendingDeployment);
    }

    let Some(manifest) = load_manifest(&instance_dir)? else {
        adapters::remove_state(&instance_dir)?;
        return Ok(RestoreReport::default());
    };

    let mut report = RestoreReport {
        warnings: verify_entries(&instance, &manifest.entries)?,
        ..RestoreReport::default()
    };

    for (index, entry) in manifest.entries.iter().enumerate() {
        let dest = paths::safe_join(&instance.game_dir, &entry.path)?;
        if let Some(backup) = &entry.backup {
            let backup_path = paths::safe_join(&paths::backup_dir(&instance_dir), backup)?;
            if backup_path.is_file() {
                if remove_file_if_exists(&dest)? {
                    report.removed.push(entry.path.clone());
                }
                move_file(&backup_path, &dest)?;
                report.restored.push(backup.clone());
            } else {
                // An interrupted earlier restore may have consumed the backup
                // after putting the original back. Never delete the
                // destination without a backup to replace it.
                report.warnings.push(Warning::OriginalBackupMissing {
                    path: backup.clone(),
                });
            }
        } else if remove_file_if_exists(&dest)? {
            report.removed.push(entry.path.clone());
        }
        save_restore_progress(&instance_dir, &manifest, &manifest.entries[index + 1..])?;
    }

    remove_state_file(&paths::deployed_file(&instance_dir))?;
    adapters::remove_state(&instance_dir)?;
    tracing::info!(
        instance = instance_id,
        removed = report.removed.len(),
        restored = report.restored.len(),
        "game files restored"
    );
    Ok(report)
}

/// Writes the entries still pending to `deployed.json` so a restore interrupted
/// halfway resumes with the remaining ones instead of touching restored files
/// again. Removes the manifest once nothing is left.
fn save_restore_progress(
    instance_dir: &Path,
    manifest: &Manifest,
    remaining: &[Entry],
) -> Result<()> {
    if remaining.is_empty() {
        remove_state_file(&paths::deployed_file(instance_dir))
    } else {
        let pending = Manifest {
            version: manifest.version,
            profile: manifest.profile.clone(),
            deployed_at: manifest.deployed_at.clone(),
            entries: remaining.to_vec(),
        };
        write_manifest(instance_dir, &pending)
    }
}

/// Computes what [`restore`] would do without touching the game or the state.
pub fn restore_plan(data_root: &Path, instance_id: &str) -> Result<RestorePlan> {
    let (instance, instance_dir, _library_dir, _game) = load_context(data_root, instance_id)?;
    ensure_game_dir(&instance)?;

    let Some(manifest) = load_manifest(&instance_dir)? else {
        return Ok(RestorePlan::default());
    };

    let mut plan = RestorePlan {
        warnings: verify_entries(&instance, &manifest.entries)?,
        ..RestorePlan::default()
    };
    let backup_root = paths::backup_dir(&instance_dir);
    for entry in &manifest.entries {
        if let Some(backup) = &entry.backup {
            let backup_path = paths::safe_join(&backup_root, backup)?;
            if backup_path.is_file() {
                plan.removed.push(entry.path.clone());
                plan.restored.push(backup.clone());
            } else {
                plan.warnings.push(Warning::OriginalBackupMissing {
                    path: backup.clone(),
                });
            }
        } else {
            plan.removed.push(entry.path.clone());
        }
    }
    Ok(plan)
}

/// Undoes an interrupted deployment so the game folder is consistent again.
///
/// Files whose hash matches the interrupted plan are removed and their
/// backups restored; anything else is left untouched and reported.
pub fn repair(data_root: &Path, instance_id: &str) -> Result<RepairReport> {
    let (instance, instance_dir, _library_dir, _game) = load_context(data_root, instance_id)?;
    ensure_game_dir(&instance)?;

    if !pending_exists(&instance_dir) {
        let warnings = match load_manifest(&instance_dir)? {
            Some(manifest) => verify_entries(&instance, &manifest.entries)?,
            None => Vec::new(),
        };
        return Ok(RepairReport {
            warnings,
            ..RepairReport::default()
        });
    }

    let pending = load_pending(&instance_dir)?;
    let known = collect_known_paths(&pending);
    let mut report = RepairReport {
        had_pending: true,
        ..RepairReport::default()
    };

    for info in known.values() {
        let dest = paths::safe_join(&instance.game_dir, &info.path)?;
        if dest.exists() && !dest.is_file() {
            report.warnings.push(Warning::NotARegularFile {
                path: info.path.clone(),
            });
            continue;
        }

        match hash_file(&dest)? {
            Some(hash) if info.hashes.contains(&hash) => {
                if remove_file_if_exists(&dest)? {
                    report.removed.push(info.path.clone());
                }
            }
            Some(_) => {
                report.warnings.push(Warning::UnknownDeployment {
                    path: info.path.clone(),
                });
                continue;
            }
            None => {}
        }

        if let Some(backup) = &info.backup {
            let backup_path = paths::safe_join(&paths::backup_dir(&instance_dir), backup)?;
            if backup_path.is_file() {
                move_file(&backup_path, &dest)?;
                report.restored.push(backup.clone());
            } else {
                report.warnings.push(Warning::OriginalBackupMissing {
                    path: info.path.clone(),
                });
            }
        }
    }

    remove_state_file(&paths::deployed_file(&instance_dir))?;
    remove_state_file(&paths::pending_file(&instance_dir))?;
    adapters::remove_state(&instance_dir)?;
    Ok(report)
}

/// Lists the paths several enabled mods provide in the active profile.
pub fn conflicts(data_root: &Path, instance_id: &str) -> Result<Vec<Conflict>> {
    let (instance, instance_dir, library_dir, game) = load_context(data_root, instance_id)?;
    let profile = load_active_profile(data_root, instance_id, &instance)?;
    Ok(desired_state(&instance, &instance_dir, &library_dir, &game, &profile)?.conflicts)
}

/// Describes the active profile and the current deployment.
pub fn status(data_root: &Path, instance_id: &str) -> Result<Status> {
    let (instance, instance_dir, library_dir, game) = load_context(data_root, instance_id)?;
    let profile = load_active_profile(data_root, instance_id, &instance)?;
    let desired = desired_state(&instance, &instance_dir, &library_dir, &game, &profile)?;

    let pending = pending_exists(&instance_dir);
    let manifest = load_manifest(&instance_dir)?;
    let mut warnings = Vec::new();
    if pending {
        warnings.push(Warning::PendingDeployment);
    }
    if let Some(manifest) = &manifest {
        warnings.extend(verify_entries(&instance, &manifest.entries)?);
    }
    warnings.extend(desired.warnings);

    Ok(Status {
        profile: profile.id,
        pending,
        deployed: manifest.map(|manifest| DeployedSummary {
            profile: manifest.profile,
            deployed_at: manifest.deployed_at,
            entries: manifest.entries.len(),
        }),
        conflicts: desired.conflicts,
        warnings,
    })
}

fn is_save_path(relative: &str, game: &GameDefinition) -> bool {
    game.is_save_path(relative)
}

fn is_managed(relative: &str, game: &GameDefinition) -> bool {
    game.is_managed(relative)
}

fn load_context(
    data_root: &Path,
    instance_id: &str,
) -> Result<(Instance, PathBuf, PathBuf, GameDefinition)> {
    paths::validate_id(instance_id)?;
    let instance = instance::load(data_root, instance_id)?;
    let instance_dir = paths::instance_dir(data_root, instance_id);
    let library_dir = paths::game_library_dir(data_root, &instance.game);
    let game = crate::game::load(data_root, &instance.game)?;
    Ok((instance, instance_dir, library_dir, game))
}

fn load_active_profile(
    data_root: &Path,
    instance_id: &str,
    instance: &Instance,
) -> Result<Profile> {
    profile::load(data_root, instance_id, &instance.active_profile)
}

fn hash_file(path: &Path) -> Result<Option<String>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(path, error)),
    };
    let mut reader = io::BufReader::new(file);
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| Error::io(path, error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(Some(hasher.finalize().to_hex().to_string()))
}

/// Removes a regular file, returning whether something was removed.
fn remove_file_if_exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Err(Error::InvalidOperation(
            OperationError::DirectoryWhereFileExpected {
                path: path.display().to_string(),
            },
        )),
        Ok(_) => {
            fs::remove_file(path).map_err(|error| Error::io(path, error))?;
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(Error::io(path, error)),
    }
}

/// Moves a file, falling back to copy + delete when `rename` crosses volumes
/// (the data directory may be on `C:` while the game lives on another disk).
mod apply;
mod plan;
mod state;

use apply::*;
use plan::*;
use state::*;

#[cfg(test)]
mod tests;
