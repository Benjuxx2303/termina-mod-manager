//! Profiles: an ordered mod list plus its own save files.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::error::{EntityKind, Error, OperationError, Result};
use crate::instance::{self, ProfileSwitchSaves};
use crate::modpack;
use crate::paths;
use crate::saveset;
use crate::toml_io;

const KIND: EntityKind = EntityKind::Profile;

/// Contents of `profiles/<id>/profile.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Order is priority: the last enabled mod wins on conflicts.
    #[serde(default)]
    pub mods: Vec<ProfileMod>,
    /// Optional save set followed when the instance uses
    /// [`ProfileSwitchSaves::FollowProfile`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_set: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileMod {
    pub id: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

impl Profile {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            mods: Vec::new(),
            save_set: None,
        }
    }

    /// Writes `profile.toml` inside the given profile directory.
    pub fn write(&self, profile_dir: &Path) -> Result<()> {
        toml_io::write(&paths::profile_toml(profile_dir), self)
    }
}

fn profile_dir(data_root: &Path, instance_id: &str, profile_id: &str) -> PathBuf {
    paths::profile_dir(&paths::instance_dir(data_root, instance_id), profile_id)
}

/// Shared mod library of the game used by an instance.
fn mod_library_dir(data_root: &Path, instance_id: &str) -> Result<PathBuf> {
    let instance = instance::load(data_root, instance_id)?;
    Ok(paths::game_library_dir(data_root, &instance.game))
}

/// Creates an empty profile.
///
/// Saves belong to save sets, not profiles; only `profile.toml` is created.
/// When `name` is blank, the id is used as the display name.
pub fn create(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    name: &str,
) -> Result<Profile> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    instance::load(data_root, instance_id)?;

    let dir = profile_dir(data_root, instance_id, profile_id);
    if dir.exists() {
        return Err(Error::AlreadyExists {
            kind: KIND,
            id: profile_id.to_string(),
        });
    }

    let name = name.trim();
    let name = if name.is_empty() { profile_id } else { name };
    let profile = Profile::new(profile_id, name);

    let result = (|| -> Result<()> {
        paths::ensure_dir(&dir)?;
        profile.write(&dir)
    })();

    match result {
        Ok(()) => Ok(profile),
        Err(err) => {
            let _ = fs::remove_dir_all(&dir);
            Err(err)
        }
    }
}

/// Loads a profile by id.
pub fn load(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<Profile> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    instance::load(data_root, instance_id)?;

    let file = paths::profile_toml(&profile_dir(data_root, instance_id, profile_id));
    if !file.is_file() {
        return Err(Error::NotFound {
            kind: KIND,
            id: profile_id.to_string(),
        });
    }
    toml_io::read(&file)
}

/// Lists the profiles of an instance, sorted by id.
pub fn list(data_root: &Path, instance_id: &str) -> Result<Vec<Profile>> {
    paths::validate_id(instance_id)?;
    instance::load(data_root, instance_id)?;

    let dir = paths::profiles_dir(&paths::instance_dir(data_root, instance_id));
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut profiles: Vec<Profile> = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|source| Error::io(&dir, source))?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::io(&dir, source))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|source| Error::io(&path, source))?;
        if !file_type.is_dir() {
            continue;
        }
        let file = paths::profile_toml(&path);
        if file.is_file() {
            profiles.push(toml_io::read(&file)?);
        }
    }
    profiles.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(profiles)
}

/// Clones a profile (its mod list and save-set link, not the saves).
///
/// When `name` is blank or absent, the source name gets a ` (copia)` suffix.
pub fn clone(
    data_root: &Path,
    instance_id: &str,
    source_id: &str,
    target_id: &str,
    name: Option<&str>,
) -> Result<Profile> {
    paths::validate_id(instance_id)?;
    paths::validate_id(source_id)?;
    paths::validate_id(target_id)?;
    instance::load(data_root, instance_id)?;

    if source_id == target_id {
        return Err(Error::InvalidOperation(OperationError::SameProfile));
    }

    let source = load(data_root, instance_id, source_id)?;
    let target_dir = profile_dir(data_root, instance_id, target_id);
    if target_dir.exists() {
        return Err(Error::AlreadyExists {
            kind: KIND,
            id: target_id.to_string(),
        });
    }

    let name = name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} (copia)", source.name));

    let mut cloned = source;
    cloned.id = target_id.to_string();
    cloned.name = name;

    let result = (|| -> Result<()> {
        paths::ensure_dir(&target_dir)?;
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

/// Changes the display name of a profile; the id stays the same.
pub fn rename(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    name: &str,
) -> Result<Profile> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::InvalidName(name.to_string()));
    }
    let mut profile = load(data_root, instance_id, profile_id)?;
    profile.name = name.to_string();
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;
    Ok(profile)
}

/// Deletes a profile and its saves. The active profile cannot be deleted.
pub fn delete(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<()> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    let instance = instance::load(data_root, instance_id)?;
    load(data_root, instance_id, profile_id)?;

    if instance.active_profile == profile_id {
        return Err(Error::ActiveProfile(profile_id.to_string()));
    }

    let dir = profile_dir(data_root, instance_id, profile_id);
    fs::remove_dir_all(&dir).map_err(|source| Error::io(&dir, source))
}

/// Result of activating a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationReport {
    pub profile: String,
    /// Save set switch, only when the instance uses `follow_profile` and the
    /// profile links a different set.
    pub save_set: Option<saveset::ActivateReport>,
}

/// Makes a profile the active one for its instance.
///
/// Saves are only switched when the instance setting is
/// [`ProfileSwitchSaves::FollowProfile`] and the profile has a `save_set`.
/// With the default `keep` the saves are never touched.
pub fn activate(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<ActivationReport> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    let mut instance = instance::load(data_root, instance_id)?;
    let profile = load(data_root, instance_id, profile_id)?;

    let mut report = ActivationReport {
        profile: profile_id.to_string(),
        save_set: None,
    };

    if instance.profile_switch_saves == ProfileSwitchSaves::FollowProfile
        && let Some(target) = &profile.save_set
        && instance.active_save_set.as_deref() != Some(target)
    {
        report.save_set = Some(saveset::activate(data_root, instance_id, target)?);
        // `saveset::activate` wrote the instance; reload before saving again.
        instance = instance::load(data_root, instance_id)?;
    }

    instance.active_profile = profile_id.to_string();
    instance::save(data_root, &instance)?;
    tracing::info!(
        instance = instance_id,
        profile = profile_id,
        "profile activated"
    );
    Ok(report)
}

/// Links a profile to a save set, or clears the link with `None`.
pub fn set_save_set(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    save_set: Option<&str>,
) -> Result<Profile> {
    if let Some(id) = save_set {
        saveset::load(data_root, instance_id, id)?;
    }
    let mut profile = load(data_root, instance_id, profile_id)?;
    profile.save_set = save_set.map(str::to_string);
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;
    Ok(profile)
}

/// Adds an installed mod to the profile as enabled.
pub fn add_mod(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    mod_id: &str,
) -> Result<Profile> {
    paths::validate_id(mod_id)?;
    let mut profile = load(data_root, instance_id, profile_id)?;
    let library_dir = mod_library_dir(data_root, instance_id)?;
    modpack::load(&library_dir, mod_id)?;

    if profile.mods.iter().any(|entry| entry.id == mod_id) {
        return Err(Error::AlreadyExists {
            kind: EntityKind::ProfileMod,
            id: mod_id.to_string(),
        });
    }

    profile.mods.push(ProfileMod {
        id: mod_id.to_string(),
        enabled: true,
    });
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;
    Ok(profile)
}

/// Removes a mod from the profile.
pub fn remove_mod(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    mod_id: &str,
) -> Result<Profile> {
    paths::validate_id(mod_id)?;
    let mut profile = load(data_root, instance_id, profile_id)?;

    let index = profile
        .mods
        .iter()
        .position(|entry| entry.id == mod_id)
        .ok_or_else(|| Error::NotFound {
            kind: EntityKind::ProfileMod,
            id: mod_id.to_string(),
        })?;
    profile.mods.remove(index);
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;
    Ok(profile)
}

/// Turns a mod of the profile on or off.
pub fn set_enabled(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    mod_id: &str,
    enabled: bool,
) -> Result<Profile> {
    paths::validate_id(mod_id)?;
    let mut profile = load(data_root, instance_id, profile_id)?;

    let entry = profile
        .mods
        .iter_mut()
        .find(|entry| entry.id == mod_id)
        .ok_or_else(|| Error::NotFound {
            kind: EntityKind::ProfileMod,
            id: mod_id.to_string(),
        })?;
    entry.enabled = enabled;
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;
    Ok(profile)
}

/// Moves a mod of the profile to a 1-based position in the priority order.
pub fn move_mod(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    mod_id: &str,
    position: usize,
) -> Result<Profile> {
    paths::validate_id(mod_id)?;
    let mut profile = load(data_root, instance_id, profile_id)?;

    let index = profile
        .mods
        .iter()
        .position(|entry| entry.id == mod_id)
        .ok_or_else(|| Error::NotFound {
            kind: EntityKind::ProfileMod,
            id: mod_id.to_string(),
        })?;
    if position == 0 || position > profile.mods.len() {
        return Err(Error::InvalidOperation(
            OperationError::PositionOutOfRange {
                max: profile.mods.len(),
            },
        ));
    }

    let entry = profile.mods.remove(index);
    profile.mods.insert(position - 1, entry);
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;
    Ok(profile)
}

/// Format marker written at the top of every `.fh2profile` file.
mod file;

pub use file::*;

#[cfg(test)]
mod tests;
