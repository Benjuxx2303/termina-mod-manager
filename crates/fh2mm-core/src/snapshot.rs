//! Saved copies (snapshots) of a profile's working state.
//!
//! Each profile keeps its snapshots in `profiles/<id>/snapshots/` as TOML
//! files named `<timestamp>-<name>.toml`. Automatic copies (created without a
//! name) are rotated, keeping only the newest
//! [`config::Config::snapshot_limit`](crate::config::Config) of them. Copies
//! named by the user are never rotated.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::config;
use crate::error::{EntityKind, Error, Result};
use crate::paths;
use crate::profile::{self, Profile, ProfileMod};
use crate::toml_io;

const KIND: EntityKind = EntityKind::Snapshot;

/// Automatic snapshots kept by default.
pub const DEFAULT_LIMIT: usize = 20;

/// Contents of one snapshot file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Name typed by the user; empty for automatic copies.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub automatic: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub mods: Vec<ProfileMod>,
}

/// Summary of a snapshot, used for listings and selectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    /// Identifier derived from the file name, without the `.toml` extension.
    pub id: String,
    pub name: String,
    pub automatic: bool,
    pub created_at: String,
    pub mods: usize,
}

/// Current state of a profile: its snapshots and whether the working copy
/// differs from the newest one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileState {
    pub snapshots: Vec<SnapshotInfo>,
    pub dirty: bool,
}

impl Snapshot {
    fn info(&self, id: &str) -> SnapshotInfo {
        SnapshotInfo {
            id: id.to_string(),
            name: self.name.clone(),
            automatic: self.automatic,
            created_at: self.created_at.clone(),
            mods: self.mods.len(),
        }
    }
}

fn profile_dir(data_root: &Path, instance_id: &str, profile_id: &str) -> PathBuf {
    paths::profile_dir(&paths::instance_dir(data_root, instance_id), profile_id)
}

fn snapshots_dir(data_root: &Path, instance_id: &str, profile_id: &str) -> PathBuf {
    paths::snapshots_dir(&profile_dir(data_root, instance_id, profile_id))
}

/// Automatic snapshot limit from `config.toml` (at least one).
pub fn limit(data_root: &Path) -> usize {
    config::load(data_root)
        .ok()
        .and_then(|config| config.snapshot_limit)
        .filter(|limit| *limit > 0)
        .unwrap_or(DEFAULT_LIMIT)
}

/// Saves the profile's current mod list as a new snapshot.
///
/// A blank or absent `name` creates an automatic copy, which is subject to
/// rotation.
pub fn save(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    name: Option<&str>,
) -> Result<SnapshotInfo> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    let profile = profile::load(data_root, instance_id, profile_id)?;

    let typed = name.map(str::trim).filter(|name| !name.is_empty());
    let (automatic, display_name, slug) = match typed {
        Some(name) => (
            false,
            name.to_string(),
            paths::slugify(name).unwrap_or_else(|| "snapshot".to_string()),
        ),
        None => (true, String::new(), "auto".to_string()),
    };

    let snapshot = Snapshot {
        name: display_name,
        automatic,
        created_at: clock::now_rfc3339(),
        mods: profile.mods.clone(),
    };

    let dir = snapshots_dir(data_root, instance_id, profile_id);
    paths::ensure_dir(&dir)?;
    let stem = unique_stem(&dir, &format!("{}-{slug}", clock::now_for_path()));
    let path = dir.join(format!("{stem}.toml"));
    toml_io::write(&path, &snapshot)?;

    if automatic {
        rotate(data_root, instance_id, profile_id)?;
    }

    tracing::info!(
        profile = profile_id,
        snapshot = stem,
        automatic,
        mods = snapshot.mods.len(),
        "profile snapshot saved"
    );
    Ok(snapshot.info(&stem))
}

/// Lists a profile's snapshots, oldest first.
pub fn list(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<Vec<SnapshotInfo>> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    profile::load(data_root, instance_id, profile_id)?;

    let dir = snapshots_dir(data_root, instance_id, profile_id);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut snapshots: Vec<SnapshotInfo> = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|source| Error::io(&dir, source))?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::io(&dir, source))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|source| Error::io(&path, source))?;
        let is_toml = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
        if !file_type.is_file() || !is_toml {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        snapshots.push(toml_io::read::<Snapshot>(&path)?.info(id));
    }
    snapshots.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(snapshots)
}

/// Reads one snapshot by id.
pub fn load(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    snapshot_id: &str,
) -> Result<Snapshot> {
    paths::validate_id(snapshot_id)?;
    let file =
        snapshots_dir(data_root, instance_id, profile_id).join(format!("{snapshot_id}.toml"));
    if !file.is_file() {
        return Err(Error::NotFound {
            kind: KIND,
            id: snapshot_id.to_string(),
        });
    }
    toml_io::read(&file)
}

/// Replaces the profile's working mod list with the snapshot contents.
///
/// The profile id, name and save-set link are preserved.
pub fn apply(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    snapshot_id: &str,
) -> Result<Profile> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    let snapshot = load(data_root, instance_id, profile_id, snapshot_id)?;
    let mut profile = profile::load(data_root, instance_id, profile_id)?;
    profile.mods = snapshot.mods;
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;

    tracing::info!(
        profile = profile_id,
        snapshot = snapshot_id,
        "profile snapshot applied"
    );
    Ok(profile)
}

/// Newest snapshot of the profile, if there is any.
pub fn latest(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
) -> Result<Option<SnapshotInfo>> {
    Ok(list(data_root, instance_id, profile_id)?.pop())
}

/// Returns the profile to its newest snapshot, discarding working changes.
pub fn restore_last(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
) -> Result<Option<SnapshotInfo>> {
    let Some(info) = latest(data_root, instance_id, profile_id)? else {
        return Ok(None);
    };
    apply(data_root, instance_id, profile_id, &info.id)?;
    Ok(Some(info))
}

/// Lists the snapshots and reports whether the working copy differs from the
/// newest one.
pub fn state(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<ProfileState> {
    let profile = profile::load(data_root, instance_id, profile_id)?;
    let snapshots = list(data_root, instance_id, profile_id)?;
    let dirty = match snapshots.last() {
        Some(info) => load(data_root, instance_id, profile_id, &info.id)?.mods != profile.mods,
        None => !profile.mods.is_empty(),
    };
    Ok(ProfileState { snapshots, dirty })
}

/// Whether the profile has changes that are not in its newest snapshot.
pub fn is_dirty(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<bool> {
    Ok(state(data_root, instance_id, profile_id)?.dirty)
}

/// Deletes the oldest automatic snapshots beyond the configured limit.
fn rotate(data_root: &Path, instance_id: &str, profile_id: &str) -> Result<()> {
    let max = limit(data_root);
    let mut automatic: Vec<SnapshotInfo> = list(data_root, instance_id, profile_id)?
        .into_iter()
        .filter(|info| info.automatic)
        .collect();
    if automatic.len() <= max {
        return Ok(());
    }

    let dir = snapshots_dir(data_root, instance_id, profile_id);
    let excess = automatic.len() - max;
    for info in automatic.drain(0..excess) {
        let file = dir.join(format!("{}.toml", info.id));
        match fs::remove_file(&file) {
            Ok(()) => tracing::info!(snapshot = info.id, "snapshot rotated out"),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => return Err(Error::io(&file, source)),
        }
    }
    Ok(())
}

/// Adds a numeric suffix until the file stem is free.
fn unique_stem(dir: &Path, base: &str) -> String {
    paths::unique_name(dir, base, ".toml")
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::instance;

    fn setup() -> (TempDir, PathBuf, String) {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        let game_dir = tmp.path().join("game");
        fs::create_dir_all(&data_root).unwrap();
        fs::create_dir_all(&game_dir).unwrap();
        let instance = instance::create(&data_root, "Test", &game_dir).unwrap();
        (tmp, data_root, instance.id)
    }

    fn set_mods(data_root: &Path, instance_id: &str, profile_id: &str, ids: &[&str]) {
        let mut profile = profile::load(data_root, instance_id, profile_id).unwrap();
        profile.mods = ids
            .iter()
            .map(|id| ProfileMod {
                id: id.to_string(),
                enabled: true,
            })
            .collect();
        profile
            .write(&profile_dir(data_root, instance_id, profile_id))
            .unwrap();
    }

    #[test]
    fn saves_and_lists_named_snapshot() {
        let (_tmp, data_root, instance) = setup();
        set_mods(&data_root, &instance, "default", &["alpha"]);

        let info = save(&data_root, &instance, "default", Some("Antes del jefe")).unwrap();

        assert!(!info.automatic);
        assert_eq!(info.name, "Antes del jefe");
        assert_eq!(info.mods, 1);
        assert!(info.id.ends_with("-antes-del-jefe"));
        let listed = list(&data_root, &instance, "default").unwrap();
        assert_eq!(listed, vec![info]);
    }

    #[test]
    fn blank_name_creates_automatic_snapshot() {
        let (_tmp, data_root, instance) = setup();

        let info = save(&data_root, &instance, "default", Some("   ")).unwrap();

        assert!(info.automatic);
        assert!(info.name.is_empty());
        assert!(info.id.ends_with("-auto"));
    }

    #[test]
    fn applies_snapshot_to_working_profile() {
        let (_tmp, data_root, instance) = setup();
        set_mods(&data_root, &instance, "default", &["alpha", "beta"]);
        let info = save(&data_root, &instance, "default", None).unwrap();
        set_mods(&data_root, &instance, "default", &["gamma"]);

        let restored = apply(&data_root, &instance, "default", &info.id).unwrap();

        let ids: Vec<_> = restored
            .mods
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(ids, ["alpha", "beta"]);
    }

    #[test]
    fn applying_missing_snapshot_fails() {
        let (_tmp, data_root, instance) = setup();

        let result = apply(&data_root, &instance, "default", "20260101-000000-auto");

        assert!(matches!(result, Err(Error::NotFound { .. })));
    }

    #[test]
    fn dirty_tracks_working_changes() {
        let (_tmp, data_root, instance) = setup();
        assert!(!is_dirty(&data_root, &instance, "default").unwrap());

        set_mods(&data_root, &instance, "default", &["alpha"]);
        assert!(is_dirty(&data_root, &instance, "default").unwrap());

        save(&data_root, &instance, "default", None).unwrap();
        assert!(!is_dirty(&data_root, &instance, "default").unwrap());

        set_mods(&data_root, &instance, "default", &["alpha", "beta"]);
        assert!(is_dirty(&data_root, &instance, "default").unwrap());

        let info = restore_last(&data_root, &instance, "default")
            .unwrap()
            .unwrap();
        assert_eq!(info.mods, 1);
        assert!(!is_dirty(&data_root, &instance, "default").unwrap());
    }

    #[test]
    fn restore_without_snapshots_returns_none() {
        let (_tmp, data_root, instance) = setup();

        let restored = restore_last(&data_root, &instance, "default").unwrap();

        assert!(restored.is_none());
    }

    #[test]
    fn rotation_keeps_only_newest_automatic_snapshots() {
        let (_tmp, data_root, instance) = setup();
        config::save(
            &data_root,
            &config::Config {
                snapshot_limit: Some(2),
                ..config::Config::default()
            },
        )
        .unwrap();

        for _ in 0..5 {
            save(&data_root, &instance, "default", None).unwrap();
        }

        let listed = list(&data_root, &instance, "default").unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|info| info.automatic));
    }

    #[test]
    fn rotation_never_removes_named_snapshots() {
        let (_tmp, data_root, instance) = setup();
        config::save(
            &data_root,
            &config::Config {
                snapshot_limit: Some(1),
                ..config::Config::default()
            },
        )
        .unwrap();
        save(&data_root, &instance, "default", Some("Importante")).unwrap();

        for _ in 0..3 {
            save(&data_root, &instance, "default", None).unwrap();
        }

        let listed = list(&data_root, &instance, "default").unwrap();
        assert_eq!(listed.iter().filter(|info| info.automatic).count(), 1);
        assert!(
            listed
                .iter()
                .any(|info| !info.automatic && info.name == "Importante")
        );
    }

    #[test]
    fn state_lists_snapshots_and_dirty_flag() {
        let (_tmp, data_root, instance) = setup();
        save(&data_root, &instance, "default", Some("Uno")).unwrap();

        let state = state(&data_root, &instance, "default").unwrap();

        assert_eq!(state.snapshots.len(), 1);
        assert!(!state.dirty);
    }

    #[test]
    fn snapshots_of_missing_profile_fail() {
        let (_tmp, data_root, instance) = setup();

        let result = save(&data_root, &instance, "missing", None);

        assert!(matches!(result, Err(Error::NotFound { .. })));
    }
}
