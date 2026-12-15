//! Steam detection, game process detection and launching through Steam.
//!
//! The game is located through the Windows registry
//! (`HKCU\Software\Valve\Steam`) or the usual Unix Steam folders,
//! `steamapps/libraryfolders.vdf` and `appmanifest_<appid>.acf`. It is always
//! launched with `steam://rungameid/<appid>` so Steam handles Steam Input and
//! playtime; the executable is never spawned directly.

use std::fs;
use std::path::{Path, PathBuf};

use sysinfo::{ProcessesToUpdate, System};

use crate::error::{Error, OperationError, Result};
use crate::paths;

/// A game installation found through Steam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInstall {
    pub steam_dir: PathBuf,
    pub library_dir: PathBuf,
    pub game_dir: PathBuf,
}

/// A Steam game with the metadata of its local manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamApp {
    pub app_id: u32,
    pub name: String,
    pub game_dir: PathBuf,
}

/// Returns the Steam installation directory.
///
/// `None` when Steam is not installed or was never run by this user.
pub fn steam_dir() -> Option<PathBuf> {
    platform_steam_dir()
}

#[cfg(windows)]
fn platform_steam_dir() -> Option<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam")
        .ok()?;
    let value: String = key.get_value("SteamPath").ok()?;
    let path = PathBuf::from(value.trim());
    path.is_dir().then_some(path)
}

#[cfg(not(windows))]
fn platform_steam_dir() -> Option<PathBuf> {
    first_existing_dir(unix_steam_candidates(
        std::env::var_os("HOME").map(PathBuf::from),
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
    ))
}

/// Steam directories used on Unix, in lookup order.
///
/// Covers the native installations under `$HOME` and the Flatpak package.
#[cfg(not(windows))]
fn unix_steam_candidates(home: Option<PathBuf>, xdg: Option<PathBuf>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut push = |path: PathBuf| {
        if !candidates.contains(&path) {
            candidates.push(path);
        }
    };

    if let Some(home) = home.as_ref().filter(|path| !path.as_os_str().is_empty()) {
        push(home.join(".steam/steam"));
        push(home.join(".local/share/Steam"));
    }
    if let Some(xdg) = xdg.filter(|path| path.is_absolute()) {
        push(xdg.join("Steam"));
    }
    if let Some(home) = home.as_ref().filter(|path| !path.as_os_str().is_empty()) {
        push(home.join(".var/app/com.valvesoftware.Steam/data/Steam"));
    }

    candidates
}

#[cfg(not(windows))]
fn first_existing_dir(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find(|path| path.is_dir())
}

/// Detects where the game with `app_id` is installed.
///
/// Returns `Ok(None)` when Steam or the game cannot be found.
pub fn detect_game(app_id: u32) -> Result<Option<GameInstall>> {
    match steam_dir() {
        Some(steam_dir) => find_game_in_steam(&steam_dir, app_id),
        None => Ok(None),
    }
}

/// Like [`detect_game`], but starting from an explicit Steam directory.
pub fn find_game_in_steam(steam_dir: &Path, app_id: u32) -> Result<Option<GameInstall>> {
    for library_dir in library_folders(steam_dir)? {
        let steamapps = library_dir.join("steamapps");
        let manifest = steamapps.join(format!("appmanifest_{app_id}.acf"));
        if !manifest.is_file() {
            continue;
        }

        let text = fs::read_to_string(&manifest).map_err(|source| Error::io(&manifest, source))?;
        let Some(installdir) = manifest_installdir(&text) else {
            continue;
        };
        let relative = installdir.replace('\\', "/");
        let Ok(game_dir) = paths::safe_join(&steamapps.join("common"), &relative) else {
            continue;
        };
        if game_dir.is_dir() {
            return Ok(Some(GameInstall {
                steam_dir: steam_dir.to_path_buf(),
                library_dir,
                game_dir,
            }));
        }
    }
    Ok(None)
}

/// Looks up the Steam game installed in `game_dir` using local manifests.
pub fn detect_app_by_dir(game_dir: &Path) -> Result<Option<SteamApp>> {
    match steam_dir() {
        Some(steam_dir) => find_app_by_dir_in(&steam_dir, game_dir),
        None => Ok(None),
    }
}

/// Finds the installed Steam game whose folder is `game_dir`.
pub fn find_app_by_dir_in(steam_dir: &Path, game_dir: &Path) -> Result<Option<SteamApp>> {
    Ok(installed_apps(steam_dir)?
        .into_iter()
        .find(|app| paths::paths_equal(&app.game_dir, game_dir)))
}

/// Looks up an installed Steam game by its manifest name or install folder.
pub fn detect_app_by_name(name: &str) -> Result<Option<SteamApp>> {
    match steam_dir() {
        Some(steam_dir) => find_app_by_name_in(&steam_dir, name),
        None => Ok(None),
    }
}

/// Finds an installed Steam game by its display name or install folder name,
/// ignoring case and surrounding whitespace.
pub fn find_app_by_name_in(steam_dir: &Path, name: &str) -> Result<Option<SteamApp>> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return Ok(None);
    }
    Ok(installed_apps(steam_dir)?.into_iter().find(|app| {
        app.name.trim().to_lowercase() == wanted
            || app
                .game_dir
                .file_name()
                .and_then(|folder| folder.to_str())
                .is_some_and(|folder| folder.trim().to_lowercase() == wanted)
    }))
}

/// Looks up an installed Steam game by AppID.
pub fn detect_app_by_id(app_id: u32) -> Result<Option<SteamApp>> {
    match steam_dir() {
        Some(steam_dir) => find_app_by_id_in(&steam_dir, app_id),
        None => Ok(None),
    }
}

/// Finds the installed Steam game with `app_id`.
pub fn find_app_by_id_in(steam_dir: &Path, app_id: u32) -> Result<Option<SteamApp>> {
    Ok(installed_apps(steam_dir)?
        .into_iter()
        .find(|app| app.app_id == app_id))
}

/// Reads every readable `appmanifest_*.acf` from the Steam libraries.
fn installed_apps(steam_dir: &Path) -> Result<Vec<SteamApp>> {
    let mut apps = Vec::new();
    for library_dir in library_folders(steam_dir)? {
        let steamapps = library_dir.join("steamapps");
        let entries = match fs::read_dir(&steamapps) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => return Err(Error::io(&steamapps, source)),
        };
        for entry in entries {
            let entry = entry.map_err(|source| Error::io(&steamapps, source))?;
            let file_name = entry.file_name();
            let file_name = file_name.to_string_lossy();
            if !file_name.starts_with("appmanifest_") || !file_name.to_lowercase().ends_with(".acf")
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            if let Some(app) = parse_manifest(&text, &steamapps) {
                apps.push(app);
            }
        }
    }
    apps.sort_by_key(|app| app.app_id);
    apps.dedup_by_key(|app| app.app_id);
    Ok(apps)
}

fn parse_manifest(text: &str, steamapps: &Path) -> Option<SteamApp> {
    let app_id = manifest_value(text, "appid")?.parse::<u32>().ok()?;
    let name = manifest_value(text, "name")?;
    let installdir = manifest_installdir(text)?;
    let relative = installdir.replace('\\', "/");
    let game_dir = paths::safe_join(&steamapps.join("common"), &relative).ok()?;
    Some(SteamApp {
        app_id,
        name,
        game_dir,
    })
}

fn library_folders(steam_dir: &Path) -> Result<Vec<PathBuf>> {
    let vdf = steam_dir.join("steamapps").join("libraryfolders.vdf");
    let mut libraries = if vdf.is_file() {
        let text = fs::read_to_string(&vdf).map_err(|source| Error::io(&vdf, source))?;
        parse_library_folders(&text)
    } else {
        Vec::new()
    };

    if !libraries
        .iter()
        .any(|library| paths::paths_equal(library, steam_dir))
    {
        libraries.insert(0, steam_dir.to_path_buf());
    }
    Ok(libraries)
}

/// Value of a quoted `key "value"` pair in an `appmanifest` file.
fn manifest_value(text: &str, key: &str) -> Option<String> {
    quoted_tokens(text)
        .windows(2)
        .find(|pair| pair[0].eq_ignore_ascii_case(key))
        .map(|pair| pair[1].clone())
}

/// `installdir` value of an `appmanifest_<appid>.acf` file.
fn manifest_installdir(text: &str) -> Option<String> {
    manifest_value(text, "installdir")
}

/// Library paths listed in `libraryfolders.vdf`, modern or legacy format.
fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let tokens = quoted_tokens(text);
    let mut libraries: Vec<PathBuf> = Vec::new();

    for pair in tokens.windows(2) {
        let (key, value) = (&pair[0], &pair[1]);
        let legacy = !key.is_empty()
            && key.bytes().all(|byte| byte.is_ascii_digit())
            && looks_like_path(value);
        if key.eq_ignore_ascii_case("path") || legacy {
            let path = PathBuf::from(value);
            if !libraries
                .iter()
                .any(|library| paths::paths_equal(library, &path))
            {
                libraries.push(path);
            }
        }
    }
    libraries
}

fn looks_like_path(value: &str) -> bool {
    let bytes = value.as_bytes();
    value.starts_with('/')
        || (bytes.len() > 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/'))
}

/// Extracts every double-quoted string, resolving VDF escapes (`\\`, `\"`).
fn quoted_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars();

    while let Some(ch) = chars.next() {
        if ch != '"' {
            continue;
        }
        let mut value = String::new();
        while let Some(ch) = chars.next() {
            match ch {
                '"' => break,
                '\\' => match chars.next() {
                    Some('\\') => value.push('\\'),
                    Some('"') => value.push('"'),
                    Some('n') => value.push('\n'),
                    Some('t') => value.push('\t'),
                    Some(other) => {
                        value.push('\\');
                        value.push(other);
                    }
                    None => value.push('\\'),
                },
                other => value.push(other),
            }
        }
        tokens.push(value);
    }
    tokens
}

/// `true` if the game installed in `game_dir` is running.
///
/// `exe` is the executable declared by the game definition. It matches by
/// executable name and, when Windows reports the process path, by path too, so
/// another unrelated process with the same name does not block the operation.
pub fn is_game_running_in(game_dir: &Path, exe: &str) -> bool {
    running_processes()
        .into_iter()
        .any(|(name, path)| process_matches_game(&name, path.as_deref(), game_dir, exe))
}

fn running_processes() -> Vec<(String, Option<PathBuf>)> {
    let Ok(mut system) = System::new_all() else {
        return Vec::new();
    };
    system.refresh_processes(ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .map(|process| {
            (
                process.name().to_string_lossy().into_owned(),
                process.exe().map(Path::to_path_buf),
            )
        })
        .collect()
}

fn process_name_matches(name: &str, exe: &str) -> bool {
    let file_name = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let exe_name = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    if file_name.eq_ignore_ascii_case(exe_name) {
        return true;
    }
    let stem = exe_name.rsplit_once('.').map_or(exe_name, |(stem, _)| stem);
    file_name.eq_ignore_ascii_case(stem)
}

fn process_matches_game(name: &str, path: Option<&Path>, game_dir: &Path, exe: &str) -> bool {
    if !process_name_matches(name, exe) {
        return false;
    }
    match path {
        Some(path) => paths::paths_equal(path, &game_dir.join(exe)),
        None => true,
    }
}

/// Steam URL that launches the game under Steam's control.
pub fn run_game_url(app_id: u32) -> String {
    format!("steam://rungameid/{app_id}")
}

/// Opens the `steam://rungameid/<app_id>` URL.
pub fn launch(app_id: u32) -> Result<()> {
    let url = run_game_url(app_id);
    tracing::info!(app_id, "launching game through Steam");
    open::that_detached(&url).map_err(|source| Error::Launch {
        url,
        message: source.to_string(),
    })
}

/// Starts the game executable directly, with `game_dir` as working directory.
///
/// The process is not waited for: the manager returns as soon as the game is
/// started.
pub fn launch_exe(game_dir: &Path, exe: &str, args: &[String]) -> Result<PathBuf> {
    if !cfg!(windows) {
        return Err(Error::InvalidOperation(
            OperationError::DirectLaunchUnsupported,
        ));
    }
    let path = paths::safe_join(game_dir, exe)?;
    if !path.is_file() {
        return Err(Error::GameExeMissing(path));
    }
    let mut command = std::process::Command::new(&path);
    command.current_dir(game_dir).args(args);
    command.spawn().map_err(|source| Error::Spawn {
        path: path.clone(),
        message: source.to_string(),
    })?;
    tracing::info!(exe = %path.display(), "game launched directly");
    Ok(path)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    const APP_ID: u32 = crate::game::FH2_STEAM_APP_ID;

    fn vdf_path(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    #[test]
    fn parses_modern_library_folders() {
        let text = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "C:\\Program Files (x86)\\Steam"
        "label"     ""
        "apps"      { "2171440" "3360954249" }
    }
    "1"
    {
        "path"      "D:\\SteamLibrary"
    }
}
"#;

        let libraries = parse_library_folders(text);

        assert_eq!(
            libraries,
            [
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
    }

    #[test]
    fn parses_legacy_library_folders() {
        let text = r#"
"LibraryFolders"
{
    "TimeNextStatsReport"   "1234567890"
    "ContentStatsID"        "-12345"
    "1"                     "D:\\SteamLibrary"
    "2"                     "E:\\Games\\Steam"
}
"#;

        let libraries = parse_library_folders(text);

        assert_eq!(
            libraries,
            [
                PathBuf::from(r"D:\SteamLibrary"),
                PathBuf::from(r"E:\Games\Steam")
            ]
        );
    }

    #[test]
    fn reads_installdir_from_manifest() {
        let text = r#"
"AppState"
{
    "appid"         "2171440"
    "name"          "Fear & Hunger 2: Termina"
    "installdir"    "Fear & Hunger 2 Termina"
}
"#;

        assert_eq!(
            manifest_installdir(text).as_deref(),
            Some("Fear & Hunger 2 Termina")
        );
    }

    #[test]
    fn manifest_without_installdir_is_none() {
        assert_eq!(
            manifest_installdir("\"AppState\" { \"appid\" \"1\" }"),
            None
        );
    }

    #[test]
    fn finds_game_across_libraries() {
        let tmp = tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        let library = tmp.path().join("Library");
        let game_dir = library.join("steamapps/common/Fear & Hunger 2 Termina");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(library.join("steamapps")).unwrap();
        let vdf = format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}",
            vdf_path(&steam),
            vdf_path(&library)
        );
        fs::write(steam.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        fs::write(
            library.join("steamapps/appmanifest_2171440.acf"),
            "\"AppState\" { \"installdir\" \"Fear & Hunger 2 Termina\" }",
        )
        .unwrap();

        let found = find_game_in_steam(&steam, APP_ID).unwrap().unwrap();

        assert!(paths::paths_equal(&found.steam_dir, &steam));
        assert!(paths::paths_equal(&found.library_dir, &library));
        assert!(paths::paths_equal(&found.game_dir, &game_dir));
    }

    #[test]
    fn missing_manifest_is_not_found() {
        let tmp = tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        fs::create_dir_all(steam.join("steamapps")).unwrap();

        assert_eq!(find_game_in_steam(&steam, APP_ID).unwrap(), None);
    }

    #[test]
    fn rejects_installdir_escaping_the_library() {
        let tmp = tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        fs::create_dir_all(steam.join("steamapps/common")).unwrap();
        fs::write(
            steam.join("steamapps/appmanifest_2171440.acf"),
            "\"AppState\" { \"installdir\" \"../../evil\" }",
        )
        .unwrap();

        assert_eq!(find_game_in_steam(&steam, APP_ID).unwrap(), None);
    }

    #[test]
    fn matches_game_executable_names() {
        assert!(process_name_matches("Game.exe", "Game.exe"));
        assert!(process_name_matches("game", "Game.exe"));
        assert!(process_name_matches("GAME.EXE", "Game.exe"));
        assert!(!process_name_matches("GameLauncher.exe", "Game.exe"));
        assert!(!process_name_matches("steam.exe", "Game.exe"));
        assert!(process_name_matches("MyGame.exe", "MyGame.exe"));
    }

    #[test]
    fn process_matches_installed_game_path() {
        let game_dir = Path::new(r"D:\SteamLibrary\steamapps\common\Fear & Hunger 2 Termina");
        let exe = game_dir.join("Game.exe");

        assert!(process_matches_game(
            "Game.exe",
            Some(&exe),
            game_dir,
            "Game.exe"
        ));
        assert!(!process_matches_game(
            "Game.exe",
            Some(Path::new(r"C:\Other\Game.exe")),
            game_dir,
            "Game.exe"
        ));
        assert!(!process_matches_game(
            "steam.exe",
            Some(&exe),
            game_dir,
            "Game.exe"
        ));
        // Without a reported path, the name alone is enough to block.
        assert!(process_matches_game("Game.exe", None, game_dir, "Game.exe"));
    }

    #[test]
    fn builds_steam_run_url() {
        assert_eq!(run_game_url(APP_ID), "steam://rungameid/2171440");
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_steam_candidates_follow_lookup_order() {
        let home = PathBuf::from("/home/user");
        let xdg = PathBuf::from("/data");

        let candidates = unix_steam_candidates(Some(home.clone()), Some(xdg.clone()));

        assert_eq!(
            candidates,
            [
                home.join(".steam/steam"),
                home.join(".local/share/Steam"),
                xdg.join("Steam"),
                home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
            ]
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_steam_candidates_ignore_relative_xdg() {
        let home = PathBuf::from("/home/user");

        let candidates = unix_steam_candidates(Some(home), Some(PathBuf::from("relative")));

        assert_eq!(candidates.len(), 3);
        assert!(!candidates.contains(&PathBuf::from("relative/Steam")));
    }

    #[cfg(not(windows))]
    #[test]
    fn first_existing_dir_picks_the_first_directory() {
        let tmp = tempdir().unwrap();
        let missing = tmp.path().join("missing");
        let steam = tmp.path().join("Steam");
        fs::create_dir_all(&steam).unwrap();

        let found = first_existing_dir(vec![missing, steam.clone()]);

        assert_eq!(found, Some(steam));
        assert_eq!(first_existing_dir(Vec::new()), None);
    }

    #[test]
    fn parses_legacy_unix_library_folders() {
        let text = r#"
"LibraryFolders"
{
    "TimeNextStatsReport"   "1234567890"
    "1"                     "/home/user/.local/share/Steam"
}
"#;

        assert_eq!(
            parse_library_folders(text),
            [PathBuf::from("/home/user/.local/share/Steam")]
        );
    }

    fn write_manifest(steamapps: &Path, app_id: u32, name: &str, installdir: &str) {
        fs::create_dir_all(steamapps).unwrap();
        let text = format!(
            "\"AppState\" {{ \"appid\" \"{app_id}\" \"name\" \"{name}\" \"installdir\" \"{installdir}\" }}"
        );
        fs::write(steamapps.join(format!("appmanifest_{app_id}.acf")), text).unwrap();
    }

    fn steam_with_two_games() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        let library = tmp.path().join("Library");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        let vdf = format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}",
            vdf_path(&steam),
            vdf_path(&library)
        );
        fs::write(steam.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        write_manifest(
            &steam.join("steamapps"),
            413150,
            "Stardew Valley",
            "Stardew Valley",
        );
        write_manifest(
            &library.join("steamapps"),
            APP_ID,
            "Fear & Hunger 2: Termina",
            "Fear & Hunger 2 Termina",
        );
        let termina = library.join("steamapps/common/Fear & Hunger 2 Termina");
        fs::create_dir_all(&termina).unwrap();
        (tmp, steam, termina)
    }

    #[test]
    fn finds_app_by_install_directory() {
        let (_tmp, steam, termina) = steam_with_two_games();

        let app = find_app_by_dir_in(&steam, &termina).unwrap().unwrap();

        assert_eq!(app.app_id, APP_ID);
        assert_eq!(app.name, "Fear & Hunger 2: Termina");
        assert!(paths::paths_equal(&app.game_dir, &termina));
        assert_eq!(find_app_by_dir_in(&steam, &steam).unwrap(), None);
    }

    #[test]
    fn finds_app_by_display_name_or_install_folder() {
        let (_tmp, steam, _termina) = steam_with_two_games();

        let by_name = find_app_by_name_in(&steam, "  fear & hunger 2: termina ")
            .unwrap()
            .unwrap();
        let by_folder = find_app_by_name_in(&steam, "FEAR & HUNGER 2 TERMINA")
            .unwrap()
            .unwrap();

        assert_eq!(by_name.app_id, APP_ID);
        assert_eq!(by_folder.app_id, APP_ID);
        assert_eq!(find_app_by_name_in(&steam, "Unknown Game").unwrap(), None);
        assert_eq!(find_app_by_name_in(&steam, "   ").unwrap(), None);
    }

    #[test]
    fn finds_app_by_app_id() {
        let (_tmp, steam, termina) = steam_with_two_games();

        let app = find_app_by_id_in(&steam, 413150).unwrap().unwrap();

        assert_eq!(app.name, "Stardew Valley");
        assert!(paths::paths_equal(
            &app.game_dir,
            &steam.join("steamapps/common/Stardew Valley")
        ));
        assert_eq!(find_app_by_id_in(&steam, 999).unwrap(), None);
        assert!(!termina.join("missing").exists());
    }

    #[test]
    fn skips_unreadable_and_malformed_manifests() {
        let (_tmp, steam, _termina) = steam_with_two_games();
        let steamapps = steam.join("steamapps");
        fs::write(steamapps.join("appmanifest_boom.acf"), "\"broken").unwrap();
        write_manifest(&steamapps, 123, "Escaped", "../../evil");
        fs::write(
            steamapps.join("appmanifest_bad.acf"),
            "\"AppState\" { \"installdir\" \"NoId\" }",
        )
        .unwrap();

        let app = find_app_by_id_in(&steam, 413150).unwrap().unwrap();

        assert_eq!(app.name, "Stardew Valley");
        assert_eq!(find_app_by_id_in(&steam, 123).unwrap(), None);
    }

    #[cfg(windows)]
    #[test]
    fn launch_exe_rejects_a_missing_executable() {
        let tmp = tempdir().unwrap();

        let result = launch_exe(tmp.path(), "Game.exe", &[]);

        assert!(matches!(result, Err(Error::GameExeMissing(_))));
    }
}
