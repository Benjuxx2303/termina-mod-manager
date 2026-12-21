//! Game instances: one per copy of the game on disk.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{EntityKind, Error, OperationError, Result};
use crate::paths;
use crate::profile;
use crate::toml_io;

/// Profile id created with every new instance.
pub const DEFAULT_PROFILE_ID: &str = "default";
/// Fallback display name of that profile; the CLI and GUI pass a translated name.
pub const DEFAULT_PROFILE_NAME: &str = "Default";

/// Current `instance.toml` schema.
///
/// 1 (no field): saves inside each profile. 2: independent save sets.
/// 3: mods live in the shared library of the game instead of the instance.
pub const SCHEMA: u32 = 3;

const KIND: EntityKind = EntityKind::Instance;

/// How mod files are placed inside `game_dir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeployMethod {
    #[default]
    Auto,
    Hardlink,
    Copy,
}

/// Whether switching the active profile also switches the active save set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileSwitchSaves {
    /// Profiles never change the saves (default).
    #[default]
    Keep,
    /// Follow the `save_set` link of the target profile.
    FollowProfile,
}

/// Contents of `instance.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    #[serde(with = "paths::slash_path")]
    pub game_dir: PathBuf,
    /// Game definition this installation uses (`games/<id>.toml`).
    #[serde(default = "default_game")]
    pub game: String,
    #[serde(default)]
    pub deploy_method: DeployMethod,
    #[serde(default = "default_profile_id")]
    pub active_profile: String,
    /// Optional per-instance Steam AppID overriding the game definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<u32>,
    /// Save set currently linked to the game folder. `None` means the manager
    /// does not manage the game saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_save_set: Option<String>,
    /// What activating a profile does with the saves.
    #[serde(default)]
    pub profile_switch_saves: ProfileSwitchSaves,
    /// Schema of this `instance.toml`; 1 (absent) needs the v1 migration.
    #[serde(default = "legacy_schema")]
    pub schema: u32,
}

fn default_game() -> String {
    crate::game::FH2_TERMINA_ID.to_string()
}

fn default_profile_id() -> String {
    DEFAULT_PROFILE_ID.to_string()
}

fn legacy_schema() -> u32 {
    1
}

impl Instance {
    /// Writes `instance.toml` inside the given instance directory.
    pub fn write(&self, instance_dir: &Path) -> Result<()> {
        toml_io::write(&paths::instance_toml(instance_dir), self)
    }

    /// Steam AppID used to launch the game: the instance override when set,
    /// otherwise the one from the game definition.
    pub fn effective_steam_app_id(&self, game: &crate::game::GameDefinition) -> Option<u32> {
        self.steam_app_id.or(game.steam_app_id)
    }
}

/// Creates an instance, deriving its id from the name.
pub fn create(data_root: &Path, name: &str, game_dir: &Path) -> Result<Instance> {
    create_named(data_root, name, game_dir, DEFAULT_PROFILE_NAME)
}

/// Creates an instance and names its default profile in the caller's language.
pub fn create_named(
    data_root: &Path,
    name: &str,
    game_dir: &Path,
    default_profile_name: &str,
) -> Result<Instance> {
    create_with_id_named(data_root, None, name, game_dir, default_profile_name)
}

/// Creates an instance with an explicit id (or a slug of the name).
pub fn create_with_id(
    data_root: &Path,
    id: Option<&str>,
    name: &str,
    game_dir: &Path,
) -> Result<Instance> {
    create_with_id_named(data_root, id, name, game_dir, DEFAULT_PROFILE_NAME)
}

/// Creates an instance with an explicit id and a localized default profile,
/// using the built-in Fear & Hunger 2 definition.
///
/// The directory skeleton from the design document is created along with a
/// default profile. Nothing inside `game_dir` is touched.
pub fn create_with_id_named(
    data_root: &Path,
    id: Option<&str>,
    name: &str,
    game_dir: &Path,
    default_profile_name: &str,
) -> Result<Instance> {
    create_with_id_named_for_game(
        data_root,
        id,
        name,
        game_dir,
        crate::game::FH2_TERMINA_ID,
        default_profile_name,
    )
}

/// Creates an instance that references a game definition by id.
pub fn create_named_for_game(
    data_root: &Path,
    name: &str,
    game_dir: &Path,
    game_id: &str,
    default_profile_name: &str,
) -> Result<Instance> {
    create_with_id_named_for_game(
        data_root,
        None,
        name,
        game_dir,
        game_id,
        default_profile_name,
    )
}

/// Alias of [`create_named_for_game`] used by callers that only need the
/// game-aware variant.
pub fn create_for_game(
    data_root: &Path,
    name: &str,
    game_dir: &Path,
    game_id: &str,
    default_profile_name: &str,
) -> Result<Instance> {
    create_named_for_game(data_root, name, game_dir, game_id, default_profile_name)
}

/// Creates an instance with an explicit id that references a game definition.
pub fn create_with_id_for_game(
    data_root: &Path,
    id: Option<&str>,
    name: &str,
    game_dir: &Path,
    game_id: &str,
    default_profile_name: &str,
) -> Result<Instance> {
    create_with_id_named_for_game(data_root, id, name, game_dir, game_id, default_profile_name)
}

/// Creates an instance with an explicit id that references a game definition
/// and carries a localized default profile name.
pub fn create_with_id_named_for_game(
    data_root: &Path,
    id: Option<&str>,
    name: &str,
    game_dir: &Path,
    game_id: &str,
    default_profile_name: &str,
) -> Result<Instance> {
    crate::game::load(data_root, game_id)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::InvalidName(name.to_string()));
    }

    let id = match id {
        Some(id) => paths::validate_id(id)?.to_string(),
        None => paths::slugify(name).ok_or_else(|| Error::InvalidName(name.to_string()))?,
    };

    if !game_dir.is_dir() {
        return Err(Error::InvalidGameDir(game_dir.to_path_buf()));
    }
    let game_dir = std::path::absolute(game_dir).map_err(|source| Error::io(game_dir, source))?;

    if let Some(existing) = list(data_root)?
        .into_iter()
        .find(|instance| paths::paths_equal(&instance.game_dir, &game_dir))
    {
        return Err(Error::DuplicateGameDir {
            existing: existing.id,
        });
    }

    let instance_dir = paths::instance_dir(data_root, &id);
    if instance_dir.exists() {
        return Err(Error::AlreadyExists { kind: KIND, id });
    }

    let instance = Instance {
        id,
        name: name.to_string(),
        game_dir,
        game: game_id.to_string(),
        steam_app_id: None,
        deploy_method: DeployMethod::default(),
        active_profile: DEFAULT_PROFILE_ID.to_string(),
        active_save_set: None,
        profile_switch_saves: ProfileSwitchSaves::default(),
        schema: SCHEMA,
    };

    let library_dir = paths::game_library_dir(data_root, game_id);
    let result = (|| -> Result<()> {
        paths::ensure_dir(&instance_dir)?;
        instance.write(&instance_dir)?;
        for dir in [
            paths::mods_dir(&library_dir),
            paths::downloads_dir(&library_dir),
            paths::state_dir(&instance_dir),
            paths::backup_dir(&instance_dir),
            paths::logs_dir(&instance_dir),
        ] {
            paths::ensure_dir(&dir)?;
        }
        profile::create(
            data_root,
            &instance.id,
            DEFAULT_PROFILE_ID,
            default_profile_name,
        )?;
        Ok(())
    })();

    match result {
        Ok(()) => Ok(instance),
        Err(err) => {
            let _ = fs::remove_dir_all(&instance_dir);
            Err(err)
        }
    }
}

/// Loads an instance by id.
pub fn load(data_root: &Path, id: &str) -> Result<Instance> {
    paths::validate_id(id)?;
    let file = paths::instance_toml(&paths::instance_dir(data_root, id));
    if !file.is_file() {
        return Err(Error::NotFound {
            kind: KIND,
            id: id.to_string(),
        });
    }
    ensure_valid_game(toml_io::read(&file)?)
}

/// The game id is used to build the shared library path, so it must be a slug.
fn ensure_valid_game(instance: Instance) -> Result<Instance> {
    paths::validate_id(&instance.game)?;
    Ok(instance)
}

/// Lists every readable instance, sorted by id.
pub fn list(data_root: &Path) -> Result<Vec<Instance>> {
    let dir = paths::instances_dir(data_root);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut instances: Vec<Instance> = Vec::new();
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
        let file = paths::instance_toml(&path);
        if file.is_file() {
            instances.push(ensure_valid_game(toml_io::read(&file)?)?);
        }
    }
    instances.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(instances)
}

/// Saves an already existing instance back to its `instance.toml`.
pub fn save(data_root: &Path, instance: &Instance) -> Result<()> {
    let dir = paths::instance_dir(data_root, &instance.id);
    if !dir.is_dir() {
        return Err(Error::NotFound {
            kind: KIND,
            id: instance.id.clone(),
        });
    }
    instance.write(&dir)
}

/// Chooses whether activating a profile also switches the save set.
pub fn set_profile_switch_saves(
    data_root: &Path,
    instance_id: &str,
    mode: ProfileSwitchSaves,
) -> Result<Instance> {
    let mut instance = load(data_root, instance_id)?;
    instance.profile_switch_saves = mode;
    save(data_root, &instance)?;
    Ok(instance)
}

/// Opens the game folder of an instance in the system file manager.
pub fn open_game_folder(data_root: &Path, id: &str) -> Result<PathBuf> {
    let instance = load(data_root, id)?;
    crate::fsutil::ensure_game_dir(&instance)?;
    let dir = instance.game_dir;
    open::that(&dir).map_err(|err| Error::Open {
        path: dir.clone(),
        message: err.to_string(),
    })?;
    tracing::info!(instance = id, path = %dir.display(), "game folder opened");
    Ok(dir)
}

/// Orders instances following `order` (unknown ids go last, sorted by id).
pub fn sort_by_order(instances: &mut [Instance], order: &[String]) {
    let rank = |id: &str| {
        order
            .iter()
            .position(|item| item == id)
            .unwrap_or(usize::MAX)
    };
    instances.sort_by(|a, b| rank(&a.id).cmp(&rank(&b.id)).then_with(|| a.id.cmp(&b.id)));
}

/// Changes the game folder of an instance.
///
/// Refuses to change it while a deployment is active or pending, or when the
/// game is running. If the instance has an active save set, the set is copied
/// into the new game folder after backing up any saves already there.
pub fn set_game_dir(data_root: &Path, id: &str, new_dir: &Path) -> Result<Instance> {
    let mut instance = load(data_root, id)?;
    let game = crate::game::load(data_root, &instance.game)?;
    if !new_dir.is_dir() {
        return Err(Error::InvalidGameDir(new_dir.to_path_buf()));
    }
    let new_dir = std::path::absolute(new_dir).map_err(|source| Error::io(new_dir, source))?;
    if paths::paths_equal(&instance.game_dir, &new_dir) {
        return Ok(instance);
    }
    if let Some(existing) = list(data_root)?
        .into_iter()
        .find(|other| other.id != id && paths::paths_equal(&other.game_dir, &new_dir))
    {
        return Err(Error::DuplicateGameDir {
            existing: existing.id,
        });
    }

    let instance_dir = paths::instance_dir(data_root, id);
    if paths::pending_file(&instance_dir).exists() {
        return Err(Error::PendingDeployment);
    }
    if paths::deployed_file(&instance_dir).exists() {
        return Err(Error::InvalidOperation(OperationError::InstanceDeployed));
    }
    if crate::steam::is_game_running_in(&instance.game_dir, &game.exe)
        || crate::steam::is_game_running_in(&new_dir, &game.exe)
    {
        return Err(Error::GameRunning);
    }
    crate::saveset::recover_pending(data_root, id)?;

    let old_dir = instance.game_dir.clone();
    instance.game_dir = new_dir.clone();
    save(data_root, &instance)?;
    if let Err(err) = crate::saveset::resync_active_to_game(data_root, id) {
        instance.game_dir = old_dir;
        let _ = save(data_root, &instance);
        return Err(err);
    }
    tracing::info!(instance = id, path = %new_dir.display(), "game folder changed");
    Ok(instance)
}

/// Changes the id of an instance: renames its data directory and updates
/// `instance.toml`, the active instance and the instance order in
/// `config.toml`.
pub fn rename_id(data_root: &Path, old_id: &str, new_id: &str) -> Result<Instance> {
    paths::validate_id(old_id)?;
    let new_id = paths::validate_id(new_id)?.to_string();
    let mut instance = load(data_root, old_id)?;
    if new_id == old_id {
        return Ok(instance);
    }
    if crate::saveset::has_pending_switch(data_root, old_id) {
        return Err(Error::InvalidOperation(OperationError::SwitchInProgress));
    }
    let old_dir = paths::instance_dir(data_root, old_id);
    let new_dir = paths::instance_dir(data_root, &new_id);
    if new_dir.exists() {
        return Err(Error::AlreadyExists {
            kind: KIND,
            id: new_id,
        });
    }
    fs::rename(&old_dir, &new_dir).map_err(|source| Error::io(&old_dir, source))?;
    instance.id = new_id.clone();
    if let Err(err) = instance.write(&new_dir) {
        let _ = fs::rename(&new_dir, &old_dir);
        return Err(err);
    }

    if let Ok(mut config) = crate::config::load(data_root) {
        let mut changed = false;
        if config.active_instance.as_deref() == Some(old_id) {
            config.active_instance = Some(new_id.clone());
            changed = true;
        }
        if let Some(position) = config.instance_order.iter().position(|id| id == old_id) {
            config.instance_order[position] = new_id.clone();
            changed = true;
        }
        if changed && let Err(err) = crate::config::save(data_root, &config) {
            tracing::warn!(%err, "could not update config after renaming instance");
        }
    }
    tracing::info!(old = old_id, new = new_id, "instance renamed");
    Ok(instance)
}

/// Sets or clears the Steam AppID override of an instance.
pub fn set_steam_app_id(data_root: &Path, id: &str, steam_app_id: Option<u32>) -> Result<Instance> {
    let mut instance = load(data_root, id)?;
    instance.steam_app_id = steam_app_id;
    save(data_root, &instance)?;
    Ok(instance)
}

/// Deletes an instance and everything inside its data directory: profiles,
/// save sets and backups. The game folder and the shared mod library of the
/// game are not touched.
pub fn delete(data_root: &Path, id: &str) -> Result<()> {
    paths::validate_id(id)?;
    load(data_root, id)?;

    let dir = paths::instance_dir(data_root, id);
    fs::remove_dir_all(&dir).map_err(|source| Error::io(&dir, source))?;

    if let Ok(mut config) = crate::config::load(data_root)
        && config.active_instance.as_deref() == Some(id)
    {
        config.active_instance = None;
        crate::config::save(data_root, &config)?;
    }
    tracing::info!(instance = id, "instance deleted");
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn setup() -> (TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        let game_dir = tmp.path().join("Game Folder");
        fs::create_dir_all(&data_root).unwrap();
        fs::create_dir_all(&game_dir).unwrap();
        (tmp, data_root, game_dir)
    }

    #[test]
    fn creates_layout_and_default_profile() {
        let (_tmp, data_root, game_dir) = setup();

        let instance = create(&data_root, "Termina (Steam)", &game_dir).unwrap();

        assert_eq!(instance.id, "termina-steam");
        assert_eq!(instance.game, crate::game::FH2_TERMINA_ID);
        assert_eq!(instance.deploy_method, DeployMethod::Auto);
        assert_eq!(instance.active_profile, DEFAULT_PROFILE_ID);

        let dir = paths::instance_dir(&data_root, &instance.id);
        assert!(paths::instance_toml(&dir).is_file());
        assert!(paths::backup_dir(&dir).is_dir());
        assert!(paths::logs_dir(&dir).is_dir());
        assert!(
            !paths::mods_dir(&dir).exists(),
            "mods live in the game library, not in the instance"
        );

        let library = paths::game_library_dir(&data_root, &instance.game);
        assert!(paths::mods_dir(&library).is_dir());
        assert!(paths::downloads_dir(&library).is_dir());

        let default_profile = paths::profile_dir(&dir, DEFAULT_PROFILE_ID);
        assert!(paths::profile_toml(&default_profile).is_file());
        assert!(
            !paths::saves_dir(&default_profile).exists(),
            "saves belong to save sets, not profiles"
        );

        let profiles = profile::list(&data_root, &instance.id).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, DEFAULT_PROFILE_NAME);
    }

    #[test]
    fn round_trips_instance_toml() {
        let (_tmp, data_root, game_dir) = setup();
        let instance = create(&data_root, "Copy", &game_dir).unwrap();

        let loaded = load(&data_root, &instance.id).unwrap();

        assert_eq!(loaded, instance);
    }

    #[test]
    fn stores_game_dir_with_forward_slashes() {
        let (_tmp, data_root, game_dir) = setup();
        let instance = create(&data_root, "Copy", &game_dir).unwrap();

        let text = fs::read_to_string(paths::instance_toml(&paths::instance_dir(
            &data_root,
            &instance.id,
        )))
        .unwrap();

        assert!(!text.contains('\\'), "unexpected backslash in:\n{text}");
        assert!(text.contains("game_dir = \""));
    }

    #[test]
    fn rejects_missing_game_dir() {
        let (_tmp, data_root, _game_dir) = setup();

        let result = create(&data_root, "Missing", &data_root.join("nope"));

        assert!(matches!(result, Err(Error::InvalidGameDir(_))));
    }

    #[test]
    fn rejects_duplicate_game_dir() {
        let (_tmp, data_root, game_dir) = setup();
        create(&data_root, "First", &game_dir).unwrap();

        let result = create(&data_root, "Second", &game_dir);

        assert!(matches!(result, Err(Error::DuplicateGameDir { .. })));
    }

    #[test]
    fn rejects_duplicate_id() {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        let first_game = tmp.path().join("first");
        let second_game = tmp.path().join("second");
        fs::create_dir_all(&data_root).unwrap();
        fs::create_dir_all(&first_game).unwrap();
        fs::create_dir_all(&second_game).unwrap();
        create_with_id(&data_root, Some("same"), "First", &first_game).unwrap();

        let result = create_with_id(&data_root, Some("same"), "Second", &second_game);

        assert!(matches!(result, Err(Error::AlreadyExists { .. })));
    }

    #[test]
    fn rejects_invalid_explicit_id() {
        let (_tmp, data_root, game_dir) = setup();

        let result = create_with_id(&data_root, Some("Bad Id"), "Name", &game_dir);

        assert!(matches!(result, Err(Error::InvalidId(_))));
    }

    #[test]
    fn rejects_empty_name() {
        let (_tmp, data_root, game_dir) = setup();

        let result = create(&data_root, "   ", &game_dir);

        assert!(matches!(result, Err(Error::InvalidName(_))));
    }

    #[test]
    fn lists_instances_sorted_by_id() {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        fs::create_dir_all(&data_root).unwrap();
        for (name, folder) in [("Zulu", "zulu"), ("Alpha", "alpha")] {
            let game_dir = tmp.path().join(folder);
            fs::create_dir_all(&game_dir).unwrap();
            create(&data_root, name, &game_dir).unwrap();
        }

        let ids: Vec<_> = list(&data_root)
            .unwrap()
            .into_iter()
            .map(|instance| instance.id)
            .collect();

        assert_eq!(ids, ["alpha", "zulu"]);
    }

    #[test]
    fn delete_removes_the_instance_and_clears_active_config() {
        let (_tmp, data_root, game_dir) = setup();
        let instance = create(&data_root, "Termina", &game_dir).unwrap();
        crate::config::set_active_instance(&data_root, &instance.id).unwrap();
        let dir = paths::instance_dir(&data_root, &instance.id);

        delete(&data_root, &instance.id).unwrap();

        assert!(!dir.exists());
        assert!(game_dir.is_dir(), "the game folder is never touched");
        let config = crate::config::load(&data_root).unwrap();
        assert_eq!(config.active_instance, None);
        assert!(matches!(
            delete(&data_root, &instance.id),
            Err(Error::NotFound { .. })
        ));
    }

    #[test]
    fn loading_unknown_instance_fails() {
        let tmp = tempfile::tempdir().unwrap();

        let result = load(tmp.path(), "nope");

        assert!(matches!(result, Err(Error::NotFound { .. })));
    }

    #[test]
    fn parses_design_example_ignoring_legacy_save_strategy() {
        let text = r#"
id = "steam"
name = "Termina (Steam)"
game_dir = "C:/Program Files (x86)/Steam/steamapps/common/Fear & Hunger 2 Termina"
steam_app_id = 2171440
deploy_method = "auto"
save_strategy = "junction"
active_profile = "default"
"#;

        let instance: Instance = toml::from_str(text).unwrap();

        assert_eq!(instance.id, "steam");
        assert_eq!(instance.deploy_method, DeployMethod::Auto);
        assert_eq!(instance.active_profile, "default");
        assert_eq!(
            instance.game_dir,
            PathBuf::from("C:/Program Files (x86)/Steam/steamapps/common/Fear & Hunger 2 Termina")
        );
    }

    #[test]
    fn open_game_folder_rejects_missing_directory() {
        let (_tmp, data_root, game_dir) = setup();
        let instance = create(&data_root, "Termina", &game_dir).unwrap();
        fs::remove_dir_all(&game_dir).unwrap();

        let err = open_game_folder(&data_root, &instance.id).unwrap_err();

        assert!(matches!(err, Error::InvalidGameDir(path) if path == game_dir));
    }

    #[test]
    fn open_game_folder_rejects_unknown_and_invalid_ids() {
        let (_tmp, data_root, _game_dir) = setup();

        let unknown = open_game_folder(&data_root, "missing").unwrap_err();
        assert!(matches!(unknown, Error::NotFound { .. }));

        let invalid = open_game_folder(&data_root, "../escape").unwrap_err();
        assert!(matches!(invalid, Error::InvalidId(_)));
    }

    #[test]
    fn rename_id_renames_directory_and_updates_config() {
        let (tmp, data_root, game_dir) = setup();
        let instance = create(&data_root, "Termina", &game_dir).unwrap();
        crate::config::set_active_instance(&data_root, &instance.id).unwrap();
        crate::config::set_instance_order(&data_root, std::slice::from_ref(&instance.id)).unwrap();
        let old_dir = paths::instance_dir(&data_root, &instance.id);

        let renamed = rename_id(&data_root, &instance.id, "termina-copy").unwrap();

        assert_eq!(renamed.id, "termina-copy");
        assert!(!old_dir.exists());
        assert!(paths::instance_dir(&data_root, "termina-copy").is_dir());
        assert_eq!(load(&data_root, "termina-copy").unwrap().id, "termina-copy");
        let config = crate::config::load(&data_root).unwrap();
        assert_eq!(config.active_instance.as_deref(), Some("termina-copy"));
        assert_eq!(config.instance_order, vec!["termina-copy".to_string()]);

        assert!(rename_id(&data_root, "termina-copy", "termina-copy").is_ok());
        let other_game = tmp.path().join("other");
        fs::create_dir_all(&other_game).unwrap();
        create(&data_root, "Other", &other_game).unwrap();
        assert!(matches!(
            rename_id(&data_root, "termina-copy", "other"),
            Err(Error::AlreadyExists { .. })
        ));
    }

    #[test]
    fn set_game_dir_validates_and_refuses_active_deployments() {
        let (tmp, data_root, game_dir) = setup();
        let first = create(&data_root, "First", &game_dir).unwrap();
        let other_dir = tmp.path().join("Other Game");
        fs::create_dir_all(&other_dir).unwrap();
        create(&data_root, "Other", &other_dir).unwrap();

        assert!(matches!(
            set_game_dir(&data_root, &first.id, &tmp.path().join("missing")),
            Err(Error::InvalidGameDir(_))
        ));
        assert!(matches!(
            set_game_dir(&data_root, &first.id, &other_dir),
            Err(Error::DuplicateGameDir { .. })
        ));

        let deployed = paths::deployed_file(&paths::instance_dir(&data_root, &first.id));
        fs::write(&deployed, b"{}").unwrap();
        let new_dir = tmp.path().join("New Game");
        fs::create_dir_all(&new_dir).unwrap();
        assert!(matches!(
            set_game_dir(&data_root, &first.id, &new_dir),
            Err(Error::InvalidOperation(OperationError::InstanceDeployed))
        ));
        fs::remove_file(&deployed).unwrap();

        let updated = set_game_dir(&data_root, &first.id, &new_dir).unwrap();

        assert_eq!(updated.game_dir, new_dir);
        assert_eq!(load(&data_root, &first.id).unwrap().game_dir, new_dir);
        assert!(game_dir.is_dir(), "the old game folder is not touched");
    }

    #[test]
    fn sorts_instances_by_configured_order() {
        let (_tmp, data_root, game_dir) = setup();
        let zulu = create_with_id(&data_root, Some("zulu"), "Zulu", &game_dir).unwrap();
        let alpha = create_with_id_second(&data_root, "alpha");
        let _ = zulu;
        let mut instances = vec![alpha, zulu];
        let order = vec!["zulu".to_string(), "missing".to_string()];

        sort_by_order(&mut instances, &order);

        let ids: Vec<&str> = instances.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["zulu", "alpha"]);
    }

    fn create_with_id_second(data_root: &Path, id: &str) -> Instance {
        Instance {
            id: id.to_string(),
            name: id.to_string(),
            game_dir: data_root.join("unused"),
            game: crate::game::FH2_TERMINA_ID.to_string(),
            steam_app_id: None,
            deploy_method: DeployMethod::Auto,
            active_profile: DEFAULT_PROFILE_ID.to_string(),
            active_save_set: None,
            profile_switch_saves: ProfileSwitchSaves::Keep,
            schema: SCHEMA,
        }
    }

    #[test]
    fn effective_steam_app_id_prefers_instance_override() {
        let (tmp, data_root, game_dir) = setup();
        let _ = tmp;
        let mut definition = crate::game::draft(&game_dir);
        definition.id = "test-game".to_string();
        definition.steam_app_id = Some(100);
        definition.write(&data_root).unwrap();
        let instance =
            create_for_game(&data_root, "Test", &game_dir, "test-game", "Default").unwrap();

        assert_eq!(instance.effective_steam_app_id(&definition), Some(100));

        let updated = set_steam_app_id(&data_root, &instance.id, Some(200)).unwrap();
        assert_eq!(updated.effective_steam_app_id(&definition), Some(200));

        let cleared = set_steam_app_id(&data_root, &instance.id, None).unwrap();
        assert_eq!(cleared.effective_steam_app_id(&definition), Some(100));
    }

    #[test]
    fn applies_defaults_for_optional_fields() {
        let text = r#"
id = "minimal"
name = "Minimal"
game_dir = "C:/Games/Termina"
"#;

        let instance: Instance = toml::from_str(text).unwrap();

        assert_eq!(instance.game, crate::game::FH2_TERMINA_ID);
        assert_eq!(instance.deploy_method, DeployMethod::Auto);
        assert_eq!(instance.active_profile, DEFAULT_PROFILE_ID);
    }
}
