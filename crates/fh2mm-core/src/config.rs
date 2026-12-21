//! Global application configuration (`config.toml`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::paths;
use crate::toml_io;

/// Current `config.toml` schema.
pub const SCHEMA: u32 = 3;

/// Contents of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// Instance used when a command does not specify one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_instance: Option<String>,

    /// Interface language code; the system language is used when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,

    /// Last folder used by a file picker.
    #[serde(
        default,
        with = "paths::optional_slash_path",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_dir: Option<PathBuf>,

    /// Automatic profile snapshots kept before rotating the oldest ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_limit: Option<usize>,

    /// Deploy the active profile before launching the game (enabled by
    /// default).
    #[serde(default = "default_true")]
    pub deploy_before_launch: bool,

    /// Keep the console window visible in the GUI build. `None` lets the
    /// interface choose a default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_console: Option<bool>,

    /// Ask before linking a save set to a profile (enabled by default).
    #[serde(default = "default_true")]
    pub confirm_save_set_switch: bool,

    /// Check for updates when the GUI starts. `None` means enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_updates: Option<bool>,

    /// Release channel followed by update checks. `None` means stable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_channel: Option<crate::update::Channel>,

    /// Preferred order of instances in selectors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instance_order: Vec<String>,

    /// Schema of this file; 1 (absent) is the v1 format.
    #[serde(default = "legacy_schema")]
    pub schema: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active_instance: None,
            language: None,
            last_dir: None,
            snapshot_limit: None,
            deploy_before_launch: true,
            show_console: None,
            confirm_save_set_switch: true,
            check_updates: None,
            update_channel: None,
            instance_order: Vec::new(),
            schema: SCHEMA,
        }
    }
}

fn default_true() -> bool {
    true
}

fn legacy_schema() -> u32 {
    1
}

/// Loads the configuration, returning defaults when the file does not exist.
pub fn load(data_root: &Path) -> Result<Config> {
    let file = paths::config_file(data_root);
    if !file.is_file() {
        return Ok(Config::default());
    }
    toml_io::read(&file)
}

/// Writes the configuration, creating the data directory if needed.
pub fn save(data_root: &Path, config: &Config) -> Result<()> {
    paths::ensure_dir(data_root)?;
    let mut config = config.clone();
    config.schema = SCHEMA;
    toml_io::write(&paths::config_file(data_root), &config)
}

/// Marks an instance as the active one.
pub fn set_active_instance(data_root: &Path, id: &str) -> Result<()> {
    paths::validate_id(id)?;
    let mut config = load(data_root)?;
    config.active_instance = Some(id.to_string());
    save(data_root, &config)
}

/// Stores the interface language so it survives restarts.
pub fn set_language(data_root: &Path, code: &str) -> Result<()> {
    let mut config = load(data_root)?;
    config.language = Some(code.to_string());
    save(data_root, &config)
}

/// Remembers the last folder used by a file picker.
pub fn set_last_dir(data_root: &Path, dir: &Path) -> Result<()> {
    let mut config = load(data_root)?;
    config.last_dir = Some(dir.to_path_buf());
    save(data_root, &config)
}

/// Enables or disables deploying the active profile before launching.
pub fn set_deploy_before_launch(data_root: &Path, enabled: bool) -> Result<()> {
    let mut config = load(data_root)?;
    config.deploy_before_launch = enabled;
    save(data_root, &config)
}

/// Stores whether the console window stays visible.
pub fn set_show_console(data_root: &Path, show: bool) -> Result<()> {
    let mut config = load(data_root)?;
    config.show_console = Some(show);
    save(data_root, &config)
}

/// Stores whether linking a profile to a save set asks for confirmation.
pub fn set_confirm_save_set_switch(data_root: &Path, enabled: bool) -> Result<()> {
    let mut config = load(data_root)?;
    config.confirm_save_set_switch = enabled;
    save(data_root, &config)
}

/// Stores whether the GUI checks for updates on startup.
pub fn set_check_updates(data_root: &Path, enabled: bool) -> Result<()> {
    let mut config = load(data_root)?;
    config.check_updates = Some(enabled);
    save(data_root, &config)
}

/// Stores the preferred order of instances. Unknown ids are dropped and
/// missing instances are appended, sorted by id.
pub fn set_instance_order(data_root: &Path, ids: &[String]) -> Result<Vec<String>> {
    let existing: Vec<String> = crate::instance::list(data_root)?
        .into_iter()
        .map(|instance| instance.id)
        .collect();
    let mut order: Vec<String> = Vec::new();
    for id in ids {
        if existing.contains(id) && !order.contains(id) {
            order.push(id.clone());
        }
    }
    for id in existing {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    let mut config = load(data_root)?;
    config.instance_order = order.clone();
    save(data_root, &config)?;
    Ok(order)
}

/// Stores the release channel followed by update checks.
pub fn set_update_channel(data_root: &Path, channel: crate::update::Channel) -> Result<()> {
    let mut config = load(data_root)?;
    config.update_channel = Some(channel);
    save(data_root, &config)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn missing_file_returns_default_config() {
        let tmp = tempdir().unwrap();

        let config = load(tmp.path()).unwrap();

        assert_eq!(config, Config::default());
    }

    #[test]
    fn saves_and_loads_active_instance() {
        let tmp = tempdir().unwrap();

        set_active_instance(tmp.path(), "steam").unwrap();
        let config = load(tmp.path()).unwrap();

        assert_eq!(config.active_instance.as_deref(), Some("steam"));
    }

    #[test]
    fn saves_and_loads_language() {
        let tmp = tempdir().unwrap();

        set_language(tmp.path(), "ru").unwrap();
        let config = load(tmp.path()).unwrap();

        assert_eq!(config.language.as_deref(), Some("ru"));
    }

    #[test]
    fn saves_and_loads_last_dir_with_slashes() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("mods").join("downloaded");

        set_last_dir(tmp.path(), &dir).unwrap();

        let config = load(tmp.path()).unwrap();
        assert_eq!(config.last_dir.as_deref(), Some(dir.as_path()));
        let text = fs::read_to_string(paths::config_file(tmp.path())).unwrap();
        assert!(text.contains("downloaded"));
        assert!(!text.contains('\\'));
    }

    #[test]
    fn deploy_before_launch_defaults_to_true() {
        let tmp = tempdir().unwrap();
        fs::write(paths::config_file(tmp.path()), "schema = 2\n").unwrap();

        let config = load(tmp.path()).unwrap();

        assert!(config.deploy_before_launch);
        assert!(Config::default().deploy_before_launch);
    }

    #[test]
    fn saves_deploy_before_launch() {
        let tmp = tempdir().unwrap();

        set_deploy_before_launch(tmp.path(), false).unwrap();

        assert!(!load(tmp.path()).unwrap().deploy_before_launch);
    }

    #[test]
    fn show_console_is_unset_by_default_and_round_trips() {
        let tmp = tempdir().unwrap();

        assert_eq!(load(tmp.path()).unwrap().show_console, None);

        set_show_console(tmp.path(), false).unwrap();
        assert_eq!(load(tmp.path()).unwrap().show_console, Some(false));
    }

    #[test]
    fn confirm_save_set_switch_defaults_to_true() {
        let tmp = tempdir().unwrap();
        fs::write(paths::config_file(tmp.path()), "schema = 2\n").unwrap();

        let config = load(tmp.path()).unwrap();

        assert!(config.confirm_save_set_switch);
        assert!(Config::default().confirm_save_set_switch);
    }

    #[test]
    fn saves_confirm_save_set_switch() {
        let tmp = tempdir().unwrap();

        set_confirm_save_set_switch(tmp.path(), false).unwrap();

        assert!(!load(tmp.path()).unwrap().confirm_save_set_switch);
    }

    #[test]
    fn check_updates_is_unset_by_default_and_round_trips() {
        let tmp = tempdir().unwrap();

        assert_eq!(load(tmp.path()).unwrap().check_updates, None);
        assert_eq!(Config::default().check_updates, None);

        set_check_updates(tmp.path(), false).unwrap();
        assert_eq!(load(tmp.path()).unwrap().check_updates, Some(false));
    }

    #[test]
    fn update_channel_is_unset_by_default_and_round_trips() {
        use crate::update::Channel;

        let tmp = tempdir().unwrap();

        assert_eq!(load(tmp.path()).unwrap().update_channel, None);

        set_update_channel(tmp.path(), Channel::Nightly).unwrap();
        assert_eq!(
            load(tmp.path()).unwrap().update_channel,
            Some(Channel::Nightly)
        );

        set_update_channel(tmp.path(), Channel::Stable).unwrap();
        assert_eq!(
            load(tmp.path()).unwrap().update_channel,
            Some(Channel::Stable)
        );
    }

    #[test]
    fn rejects_invalid_instance_id() {
        let tmp = tempdir().unwrap();

        let result = set_active_instance(tmp.path(), "Not Valid");

        assert!(matches!(result, Err(crate::Error::InvalidId(_))));
    }

    #[test]
    fn rounds_trips_empty_config() {
        let tmp = tempdir().unwrap();
        let config = Config::default();

        save(tmp.path(), &config).unwrap();

        assert_eq!(load(tmp.path()).unwrap(), config);
    }

    #[test]
    fn instance_order_filters_unknown_and_appends_missing() {
        use crate::instance;

        let tmp = tempdir().unwrap();
        let data_root = tmp.path().join("data");
        fs::create_dir_all(&data_root).unwrap();
        for id in ["alpha", "beta", "gamma"] {
            let dir = tmp.path().join(id);
            fs::create_dir_all(&dir).unwrap();
            instance::create_with_id(&data_root, Some(id), id, &dir).unwrap();
        }

        let order = set_instance_order(
            &data_root,
            &[
                "gamma".to_string(),
                "ghost".to_string(),
                "gamma".to_string(),
            ],
        )
        .unwrap();

        assert_eq!(order, ["gamma", "alpha", "beta"]);
        assert_eq!(load(&data_root).unwrap().instance_order, order);
    }

    #[test]
    fn invalid_toml_is_reported() {
        let tmp = tempdir().unwrap();
        fs::write(paths::config_file(tmp.path()), "active_instance = [").unwrap();

        let result = load(tmp.path());

        assert!(matches!(result, Err(crate::Error::TomlDeserialize { .. })));
    }
}
