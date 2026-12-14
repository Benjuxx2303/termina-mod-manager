//! One-way migrations of the on-disk layout.
//!
//! - v1 -> v2: saves move out of each profile into independent save sets.
//! - v2 -> v3: mods and downloads move from each instance into the shared
//!   library of its game (`games/<game_id>/mods` and `downloads`), so every
//!   instance of the same game shares them and different games never do.
//!
//! What is about to change is first copied to `state/backup/migration-vN-<date>/`
//! inside the instance, and every step is logged. The schema stored in
//! `instance.toml` marks each migration as done, so a second run does nothing.

use std::fs;
use std::path::{Path, PathBuf};

use crate::clock::now_for_path;
use crate::error::{Error, OperationError, Result};
use crate::fsutil::dir_is_empty;
use crate::instance::{self, Instance};
use crate::modpack::{self, Mod};
use crate::paths;
use crate::profile;
use crate::saveset;

/// Summary of everything the migration did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrationReport {
    pub instances: Vec<String>,
    pub save_sets: Vec<String>,
    /// Mods moved into the shared library of their game.
    pub mods: usize,
    /// One backup directory per migrated instance.
    pub backups: Vec<PathBuf>,
}

impl MigrationReport {
    fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }
}

/// Migrates every instance below the current schema found in `data_root`.
///
/// Returns `None` when there is nothing to migrate.
pub fn run_if_needed(data_root: &Path) -> Result<Option<MigrationReport>> {
    let mut report = MigrationReport::default();

    for mut instance in instance::list(data_root)? {
        if instance.schema >= instance::SCHEMA {
            continue;
        }
        if instance.schema < 2 {
            migrate_saves_from_v1(data_root, &mut instance, &mut report)?;
            instance.schema = 2;
        }
        if instance.schema < 3 {
            migrate_mods_to_library(data_root, &mut instance, &mut report)?;
            instance.schema = 3;
        }
        instance::save(data_root, &instance)?;
        report.instances.push(instance.id.clone());
    }

    if report.is_empty() {
        return Ok(None);
    }

    let mut config = crate::config::load(data_root)?;
    config.schema = crate::config::SCHEMA;
    crate::config::save(data_root, &config)?;

    tracing::info!(
        instances = report.instances.len(),
        save_sets = report.save_sets.len(),
        mods = report.mods,
        "on-disk migration finished"
    );
    Ok(Some(report))
}

// ---------------------------------------------------------------------------
// v1 -> v2: per-profile saves become independent save sets
// ---------------------------------------------------------------------------

fn migrate_saves_from_v1(
    data_root: &Path,
    instance: &mut Instance,
    total: &mut MigrationReport,
) -> Result<()> {
    let instance_dir = paths::instance_dir(data_root, &instance.id);

    // 1. Full backup of every legacy profile saves directory.
    let mut backup = None;
    for legacy in legacy_profiles(data_root, instance) {
        let source = paths::saves_dir(&profile_dir(data_root, &instance.id, &legacy));
        if source.is_dir() {
            let target = backup
                .get_or_insert_with(|| unique_backup_dir(&instance_dir, "migration-v2"))
                .join("profiles")
                .join(&legacy)
                .join("saves");
            saveset::copy_dir_contents(&source, &target)?;
        }
    }

    // 2. One save set per profile with saves, plus the active profile.
    let mut active_set = None;
    for profile in profile::list(data_root, &instance.id)? {
        let source = paths::saves_dir(&profile_dir(data_root, &instance.id, &profile.id));
        let has_saves = source.is_dir() && !dir_is_empty(&source)?;
        let is_active = profile.id == instance.active_profile;
        if !has_saves && !is_active {
            continue;
        }

        let id = available_set_id(data_root, &instance.id, &profile.id);
        let saveset = saveset::create(data_root, &instance.id, &id, &profile.name)?;
        if has_saves {
            let target = saveset::saves_dir(data_root, &instance.id, &saveset.id)?;
            saveset::copy_dir_contents(&source, &target)?;
        }
        profile::set_save_set(data_root, &instance.id, &profile.id, Some(&saveset.id))?;
        total
            .save_sets
            .push(format!("{}/{}", instance.id, saveset.id));

        if is_active {
            active_set = Some(saveset.id);
        }
    }

    // 3. Adopt the set of the active profile and update the instance.
    let active = active_set.or_else(|| {
        saveset::list(data_root, &instance.id)
            .ok()
            .and_then(|sets| sets.first().map(|set| set.id.clone()))
    });
    let active = active.unwrap_or_else(|| saveset::ORIGINAL_ID.to_string());

    instance.active_save_set = Some(active.clone());
    // Save the schema first so an interrupted run does not repeat this step.
    instance.schema = 2;
    instance::save(data_root, instance)?;
    saveset::activate(data_root, &instance.id, &active)?;

    if let Some(backup) = backup {
        total.backups.push(backup);
    }
    tracing::info!(
        instance = instance.id,
        save_set = active,
        "instance migrated from v1"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// v2 -> v3: instance mods move to the shared library of the game
// ---------------------------------------------------------------------------

fn migrate_mods_to_library(
    data_root: &Path,
    instance: &mut Instance,
    total: &mut MigrationReport,
) -> Result<()> {
    paths::validate_id(&instance.game)?;
    let instance_dir = paths::instance_dir(data_root, &instance.id);
    let source_mods = paths::mods_dir(&instance_dir);
    let source_downloads = paths::downloads_dir(&instance_dir);
    let library_dir = paths::game_library_dir(data_root, &instance.game);

    let mut backup = None;
    if source_mods.is_dir() || source_downloads.is_dir() {
        let backup_dir = unique_backup_dir(&instance_dir, "migration-v3");
        if source_mods.is_dir() {
            saveset::copy_dir_contents(&source_mods, &backup_dir.join("mods"))?;
        }
        if source_downloads.is_dir() {
            saveset::copy_dir_contents(&source_downloads, &backup_dir.join("downloads"))?;
        }
        backup = Some(backup_dir);
    }

    paths::ensure_dir(&paths::mods_dir(&library_dir))?;
    paths::ensure_dir(&paths::downloads_dir(&library_dir))?;

    let mut renames: Vec<(String, String)> = Vec::new();
    for id in mod_ids(&source_mods)? {
        let installed = modpack::load(&instance_dir, &id)?;
        let source = paths::mod_dir(&instance_dir, &id);
        let target = paths::mod_dir(&library_dir, &id);

        if !target.exists() {
            move_dir(&source, &target)?;
            total.mods += 1;
            continue;
        }

        // Another instance of the same game already brought a mod with this id.
        let existing = modpack::load(&library_dir, &id)?;
        if same_mod(&existing, &installed) {
            // Identical copy: keep the library one and drop the duplicate.
            fs::remove_dir_all(&source).map_err(|error| Error::io(&source, error))?;
            continue;
        }

        let new_id = available_mod_id(&library_dir, &id, &instance.id);
        let new_target = paths::mod_dir(&library_dir, &new_id);
        move_dir(&source, &new_target)?;
        let mut renamed = installed;
        renamed.id = new_id.clone();
        renamed.write_to(&new_target)?;
        renames.push((id, new_id));
        total.mods += 1;
    }

    if !renames.is_empty() {
        rewrite_profile_refs(data_root, &instance.id, &renames)?;
    }

    if source_downloads.is_dir() {
        copy_downloads(&source_downloads, &paths::downloads_dir(&library_dir))?;
    }

    remove_dir_if_exists(&source_mods)?;
    remove_dir_if_exists(&source_downloads)?;

    if let Some(backup) = backup {
        total.backups.push(backup);
    }
    tracing::info!(
        instance = instance.id,
        game = instance.game,
        mods = total.mods,
        "instance mods moved to the shared game library"
    );
    Ok(())
}

fn mod_ids(source_mods: &Path) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    if !source_mods.is_dir() {
        return Ok(ids);
    }
    let entries = fs::read_dir(source_mods).map_err(|error| Error::io(source_mods, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| Error::io(source_mods, error))?;
        let path = entry.path();
        if !path.is_dir() || !paths::mod_toml(&path).is_file() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            ids.push(name.to_string());
        }
    }
    ids.sort();
    Ok(ids)
}

fn same_mod(a: &Mod, b: &Mod) -> bool {
    a.files == b.files && a.ignored_files == b.ignored_files
}

fn available_mod_id(library_dir: &Path, base: &str, instance_id: &str) -> String {
    let candidate = format!("{base}-{instance_id}");
    if !paths::mod_dir(library_dir, &candidate).exists() {
        return candidate;
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base}-{instance_id}-{counter}");
        if !paths::mod_dir(library_dir, &candidate).exists() {
            return candidate;
        }
        counter += 1;
    }
}

/// Rewrites the profile entries that pointed at a renamed mod.
fn rewrite_profile_refs(
    data_root: &Path,
    instance_id: &str,
    renames: &[(String, String)],
) -> Result<()> {
    for mut profile in profile::list(data_root, instance_id)? {
        let mut changed = false;
        for entry in &mut profile.mods {
            if let Some((_, new_id)) = renames.iter().find(|(old, _)| *old == entry.id) {
                entry.id = new_id.clone();
                changed = true;
            }
        }
        if changed {
            // A profile could end up with the same id twice after the rename.
            let mut seen = std::collections::HashSet::new();
            profile.mods.retain(|entry| seen.insert(entry.id.clone()));
            profile.write(&profile_dir(data_root, instance_id, &profile.id))?;
        }
    }
    Ok(())
}

/// Copies the archives of an instance to the library, picking a free name when
/// one is already there.
fn copy_downloads(source: &Path, target: &Path) -> Result<()> {
    let mut entries: Vec<PathBuf> = Vec::new();
    let read = fs::read_dir(source).map_err(|error| Error::io(source, error))?;
    for entry in read {
        let entry = entry.map_err(|error| Error::io(source, error))?;
        let path = entry.path();
        if path.is_file() {
            entries.push(path);
        }
    }
    entries.sort();

    for path in entries {
        let Some(file_name) = path.file_name() else {
            continue;
        };
        let mut candidate = target.join(file_name);
        if candidate.exists() {
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_else(|| "archive".to_string());
            let extension = path.extension().and_then(|ext| ext.to_str());
            let mut counter = 2;
            loop {
                let name = match extension {
                    Some(extension) => format!("{stem}-{counter}.{extension}"),
                    None => format!("{stem}-{counter}"),
                };
                candidate = target.join(name);
                if !candidate.exists() {
                    break;
                }
                counter += 1;
                if counter > 1_000 {
                    return Err(Error::InvalidOperation(
                        OperationError::NoFreeNameWhileCopying,
                    ));
                }
            }
        }
        fs::copy(&path, &candidate).map_err(|error| Error::io(&candidate, error))?;
    }
    Ok(())
}

fn move_dir(source: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        paths::ensure_dir(parent)?;
    }
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            saveset::copy_dir_contents(source, target)?;
            fs::remove_dir_all(source).map_err(|error| Error::io(source, error))
        }
    }
}

fn remove_dir_if_exists(dir: &Path) -> Result<()> {
    if dir.is_dir() {
        fs::remove_dir_all(dir).map_err(|error| Error::io(dir, error))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers shared by both migrations
// ---------------------------------------------------------------------------

fn legacy_profiles(data_root: &Path, instance: &Instance) -> Vec<String> {
    let dir = paths::profiles_dir(&paths::instance_dir(data_root, &instance.id));
    let mut ids = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.path().join("profile.toml").is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                ids.push(name.to_string());
            }
        }
    }
    ids.sort();
    ids
}

fn profile_dir(data_root: &Path, instance_id: &str, profile_id: &str) -> PathBuf {
    paths::profile_dir(&paths::instance_dir(data_root, instance_id), profile_id)
}

fn available_set_id(data_root: &Path, instance_id: &str, base: &str) -> String {
    let dir = paths::savesets_dir(&paths::instance_dir(data_root, instance_id));
    if !dir.join(base).exists() {
        return base.to_string();
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base}-{counter}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
        counter += 1;
    }
}

fn unique_backup_dir(instance_dir: &Path, prefix: &str) -> PathBuf {
    let dir = paths::backup_dir(instance_dir);
    let base = format!("{prefix}-{}", now_for_path());
    dir.join(paths::unique_name(&dir, &base, ""))
}

#[cfg(test)]
mod tests;
