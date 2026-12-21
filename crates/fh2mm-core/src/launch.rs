//! Launching the game, either through Steam or by running its executable.
//!
//! Both ways first make sure the game is not already running and, unless the
//! setting is disabled, deploy the active profile so the game starts with the
//! mods it should.

use std::path::{Path, PathBuf};

use crate::config;
use crate::deploy::{self, DeployOptions};
use crate::error::{Error, OperationError, Result};
use crate::game;
use crate::instance;
use crate::steam;

/// How the game is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMethod {
    /// `steam://rungameid/<appid>`; keeps Steam Input and playtime.
    Steam,
    /// Runs the executable directly from the game folder.
    Exe,
}

/// What [`launch`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchReport {
    pub method: LaunchMethod,
    /// `true` when the active profile was deployed before launching.
    pub deployed: bool,
    /// Steam URL used, for the Steam method.
    pub url: Option<String>,
    /// Executable started, for the direct method.
    pub exe: Option<PathBuf>,
}

/// Launches the game of an instance.
pub fn launch(data_root: &Path, instance_id: &str, method: LaunchMethod) -> Result<LaunchReport> {
    if method == LaunchMethod::Exe && !cfg!(windows) {
        return Err(Error::InvalidOperation(
            OperationError::DirectLaunchUnsupported,
        ));
    }
    let instance = instance::load(data_root, instance_id)?;
    let game = game::load(data_root, &instance.game)?;
    if !instance.game_dir.is_dir() {
        return Err(Error::InvalidGameDir(instance.game_dir.clone()));
    }
    if steam::is_game_running_in(&instance.game_dir, &game.exe) {
        return Err(Error::GameRunning);
    }

    let mut report = LaunchReport {
        method,
        deployed: false,
        url: None,
        exe: None,
    };

    if config::load(data_root)?.deploy_before_launch {
        deploy::deploy(data_root, instance_id, &DeployOptions::default())?;
        report.deployed = true;
    }

    match method {
        LaunchMethod::Steam => {
            let app_id = instance
                .effective_steam_app_id(&game)
                .ok_or(Error::NoSteamAppId)?;
            steam::launch(app_id)?;
            report.url = Some(steam::run_game_url(app_id));
        }
        LaunchMethod::Exe => {
            report.exe = Some(steam::launch_exe(
                &instance.game_dir,
                &game.exe,
                &game.launch_args,
            )?);
        }
    }

    tracing::info!(
        instance = instance_id,
        method = ?method,
        deployed = report.deployed,
        "game launched"
    );
    Ok(report)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::game::{Engine, GameDefinition};

    fn setup() -> (TempDir, PathBuf, PathBuf, String) {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        let game_dir = tmp.path().join("game");
        fs::create_dir_all(&data_root).unwrap();
        fs::create_dir_all(&game_dir).unwrap();

        let definition = GameDefinition {
            id: "test-game".to_string(),
            name: "Test Game".to_string(),
            engine: Engine::Other,
            content_root: String::new(),
            exe: "Game.exe".to_string(),
            steam_app_id: None,
            save_dir: "save".to_string(),
            managed_files: Vec::new(),
            mod_roots: Vec::new(),
            launch_args: Vec::new(),
        };
        definition.write(&data_root).unwrap();
        let instance =
            instance::create_for_game(&data_root, "Test", &game_dir, "test-game", "Default")
                .unwrap();
        config::set_deploy_before_launch(&data_root, false).unwrap();
        (tmp, data_root, game_dir, instance.id)
    }

    #[test]
    fn steam_launch_requires_an_app_id() {
        let (_tmp, data_root, _game_dir, instance_id) = setup();

        let result = launch(&data_root, &instance_id, LaunchMethod::Steam);

        assert!(matches!(result, Err(Error::NoSteamAppId)));
    }

    #[cfg(windows)]
    #[test]
    fn direct_launch_reports_a_missing_executable() {
        let (_tmp, data_root, game_dir, instance_id) = setup();

        let result = launch(&data_root, &instance_id, LaunchMethod::Exe);

        assert!(
            matches!(result, Err(Error::GameExeMissing(path)) if path == game_dir.join("Game.exe"))
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn direct_launch_is_rejected_outside_windows() {
        let (_tmp, data_root, _game_dir, instance_id) = setup();

        let result = launch(&data_root, &instance_id, LaunchMethod::Exe);

        assert!(matches!(
            result,
            Err(Error::InvalidOperation(
                OperationError::DirectLaunchUnsupported
            ))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn rejects_a_missing_game_folder() {
        let (_tmp, data_root, game_dir, instance_id) = setup();
        fs::remove_dir_all(game_dir).unwrap();

        let result = launch(&data_root, &instance_id, LaunchMethod::Exe);

        assert!(matches!(result, Err(Error::InvalidGameDir(_))));
    }
}
