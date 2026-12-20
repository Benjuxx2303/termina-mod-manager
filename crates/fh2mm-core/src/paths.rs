//! Filesystem layout of the application and path-safety helpers.

use std::env;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Deserializer, Serializer};

use crate::error::{Error, Result};

/// Application folder name inside the platform data base.
pub const APP_DIR: &str = "fh2mm";
/// File next to the executable that switches to portable data.
pub const PORTABLE_FLAG: &str = "portable.flag";
/// Data folder used in portable mode.
pub const DATA_DIR: &str = "data";

/// Resolves the application data directory.
///
/// Portable mode: when `portable.flag` sits next to the executable, data lives
/// in `<exe_dir>/data`. Otherwise the platform default is used:
/// `%APPDATA%\fh2mm` on Windows, `$XDG_DATA_HOME/fh2mm` (or
/// `$HOME/.local/share/fh2mm`) on Unix.
pub fn data_root(exe_path: &Path) -> Result<PathBuf> {
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| Error::InvalidExePath(exe_path.to_path_buf()))?;
    data_root_with(exe_dir, default_data_base())
}

#[cfg(windows)]
fn default_data_base() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(windows))]
fn default_data_base() -> Option<PathBuf> {
    unix_data_base(
        env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        env::var_os("HOME").map(PathBuf::from),
    )
}

/// `$XDG_DATA_HOME` when it is absolute, otherwise `$HOME/.local/share`.
#[cfg(not(windows))]
fn unix_data_base(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let xdg = xdg.filter(|path| path.is_absolute());
    xdg.or_else(|| {
        home.filter(|path| !path.as_os_str().is_empty())
            .map(|path| path.join(".local/share"))
    })
}

fn data_root_with(exe_dir: &Path, base: Option<PathBuf>) -> Result<PathBuf> {
    if exe_dir.join(PORTABLE_FLAG).is_file() {
        Ok(exe_dir.join(DATA_DIR))
    } else {
        Ok(base
            .map(|base| base.join(APP_DIR))
            .ok_or(Error::MissingDataDir)?)
    }
}

/// Path of `config.toml` inside the data directory.
pub fn config_file(data_root: &Path) -> PathBuf {
    data_root.join("config.toml")
}

/// Extra language catalogs copied by the user, one `.toml` per language.
pub fn lang_dir(data_root: &Path) -> PathBuf {
    data_root.join("lang")
}

/// Game definitions added by the user, one `.toml` per game.
pub fn games_dir(data_root: &Path) -> PathBuf {
    data_root.join("games")
}

/// Shared data of a game: `games/<game_id>/`.
///
/// The mod library (`mods/`), the original archives (`downloads/`) and the
/// import staging area (`tmp/`) live here, so every instance that uses the
/// same game definition shares its mods and games never share anything.
/// `games_dir` also holds the `<game_id>.toml` definitions; both coexist
/// because only files are read as definitions.
pub fn game_library_dir(data_root: &Path, game_id: &str) -> PathBuf {
    games_dir(data_root).join(game_id)
}

/// `instances/` folder of the data directory.
pub fn instances_dir(data_root: &Path) -> PathBuf {
    data_root.join("instances")
}

/// Folder of one instance inside the data directory.
pub fn instance_dir(data_root: &Path, id: &str) -> PathBuf {
    instances_dir(data_root).join(id)
}

/// `instance.toml` of an instance folder.
pub fn instance_toml(instance_dir: &Path) -> PathBuf {
    instance_dir.join("instance.toml")
}

/// Original archives imported for a library (`<library>/downloads`).
pub fn downloads_dir(library_dir: &Path) -> PathBuf {
    library_dir.join("downloads")
}

/// Mods of a game library (`<library>/mods`).
pub fn mods_dir(library_dir: &Path) -> PathBuf {
    library_dir.join("mods")
}

/// Folder of one mod inside a game library.
pub fn mod_dir(library_dir: &Path, id: &str) -> PathBuf {
    mods_dir(library_dir).join(id)
}

/// `mod.toml` of a mod folder.
pub fn mod_toml(mod_dir: &Path) -> PathBuf {
    mod_dir.join("mod.toml")
}

/// Files that will be copied into `game_dir` when the mod is deployed.
pub fn mod_files_dir(mod_dir: &Path) -> PathBuf {
    mod_dir.join("files")
}

/// Files from the archive that are not part of the game (readmes, screenshots).
pub fn mod_extra_dir(mod_dir: &Path) -> PathBuf {
    mod_dir.join("extra")
}

/// `profiles/` folder of an instance.
pub fn profiles_dir(instance_dir: &Path) -> PathBuf {
    instance_dir.join("profiles")
}

/// Folder of one profile inside an instance.
pub fn profile_dir(instance_dir: &Path, id: &str) -> PathBuf {
    profiles_dir(instance_dir).join(id)
}

/// `profile.toml` of a profile folder.
pub fn profile_toml(profile_dir: &Path) -> PathBuf {
    profile_dir.join("profile.toml")
}

/// Saved copies of a profile's working state.
pub fn snapshots_dir(profile_dir: &Path) -> PathBuf {
    profile_dir.join("snapshots")
}

/// Legacy per-profile saves from schema 1. Only read during the migration.
pub fn saves_dir(profile_dir: &Path) -> PathBuf {
    profile_dir.join("saves")
}

/// `savesets/` folder of an instance.
pub fn savesets_dir(instance_dir: &Path) -> PathBuf {
    instance_dir.join("savesets")
}

/// Folder of one save set inside an instance.
pub fn saveset_dir(instance_dir: &Path, id: &str) -> PathBuf {
    savesets_dir(instance_dir).join(id)
}

/// `saveset.toml` of a save set folder.
pub fn saveset_toml(saveset_dir: &Path) -> PathBuf {
    saveset_dir.join("saveset.toml")
}

/// Game saves owned by a save set.
pub fn saveset_saves_dir(saveset_dir: &Path) -> PathBuf {
    saveset_dir.join("saves")
}

/// `state/` folder of an instance.
pub fn state_dir(instance_dir: &Path) -> PathBuf {
    instance_dir.join("state")
}

/// Backup folder of the instance state.
pub fn backup_dir(instance_dir: &Path) -> PathBuf {
    state_dir(instance_dir).join("backup")
}

/// What is currently deployed into `game_dir`.
pub fn deployed_file(instance_dir: &Path) -> PathBuf {
    state_dir(instance_dir).join("deployed.json")
}

/// Plan of a deployment that is in progress (left behind if it is interrupted).
pub fn pending_file(instance_dir: &Path) -> PathBuf {
    state_dir(instance_dir).join("pending.json")
}

/// Persistent state of the shared-file adapters (e.g. the original
/// `plugins.js` captured before merging).
pub fn adapters_file(instance_dir: &Path) -> PathBuf {
    state_dir(instance_dir).join("adapters.json")
}

/// Import staging area of a library (`<library>/tmp`).
pub fn tmp_dir(library_dir: &Path) -> PathBuf {
    library_dir.join("tmp")
}

/// `logs/` folder of the data directory.
pub fn logs_dir(instance_dir: &Path) -> PathBuf {
    instance_dir.join("logs")
}

/// Global log directory shared by every instance and by the CLI and GUI.
pub fn app_logs_dir(data_root: &Path) -> PathBuf {
    data_root.join("logs")
}

/// Log file of the application.
pub fn app_log_file(data_root: &Path) -> PathBuf {
    app_logs_dir(data_root).join("fh2mm.log")
}

/// Creates a directory (and its parents) if needed.
pub fn ensure_dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).map_err(|source| Error::io(path, source))
}

/// Writes a file by first writing a sibling temporary file and then renaming
/// it over the target.
pub fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::InvalidPath(path.to_path_buf()))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::InvalidPath(path.to_path_buf()))?;
    let tmp = parent.join(format!(".{file_name}.tmp"));

    std::fs::write(&tmp, contents).map_err(|source| Error::io(&tmp, source))?;
    std::fs::rename(&tmp, path).map_err(|source| {
        let _ = std::fs::remove_file(&tmp);
        Error::io(path, source)
    })
}

/// Joins a relative path to `base`, rejecting anything that could escape it:
/// `..` components, absolute paths, Windows prefixes (drive letters, UNC) and
/// components Win32 would reinterpret (see [`validate_relative`]).
pub fn safe_join(base: &Path, relative: &str) -> Result<PathBuf> {
    Ok(base.join(relative_components(relative)?))
}

/// Checks that `relative` is a safe path to materialize on every platform,
/// with the same rules as [`safe_join`], without joining it to a base.
pub fn validate_relative(relative: &str) -> Result<()> {
    relative_components(relative).map(|_| ())
}

fn relative_components(relative: &str) -> Result<PathBuf> {
    // Treat backslashes as separators everywhere so the same archive or
    // manifest resolves to the same path on Unix and on Windows.
    let normalized = relative.replace('\\', "/");
    if normalized.is_empty() || has_windows_prefix(&normalized) {
        return Err(Error::InvalidRelativePath(relative.to_string()));
    }

    let mut normal = PathBuf::new();
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(part) => {
                if !is_valid_component(part) {
                    return Err(Error::InvalidRelativePath(relative.to_string()));
                }
                normal.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(Error::InvalidRelativePath(relative.to_string()));
            }
        }
    }

    if normal.as_os_str().is_empty() {
        return Err(Error::InvalidRelativePath(relative.to_string()));
    }
    Ok(normal)
}

/// Whether a single path component is safe to create on every platform.
///
/// Rejects the names Win32 would reinterpret: empty names, `:`, control
/// characters, spaces or dots at the end (Win32 trims them, so `.. ` or
/// `...` would turn into `..`) and reserved device names such as `CON`,
/// `NUL` or `COM1`, with or without an extension.
fn is_valid_component(part: &std::ffi::OsStr) -> bool {
    let Some(text) = part.to_str() else {
        return false;
    };
    if text.is_empty()
        || text.contains(':')
        || text.contains('\\')
        || text.chars().any(|ch| (ch as u32) < 0x20)
        || text.ends_with([' ', '.'])
    {
        return false;
    }
    let stem = text
        .split('.')
        .next()
        .unwrap_or(text)
        .to_ascii_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    !RESERVED.contains(&stem.as_str())
}

/// Windows absolute paths are not valid components on Unix, where a drive
/// letter would become an ordinary file name. Reject them on every platform.
fn has_windows_prefix(relative: &str) -> bool {
    let bytes = relative.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    drive || relative.starts_with("\\\\") || relative.starts_with("//")
}

/// Compares paths with the rules of the platform: case-insensitive and
/// ignoring slash style on Windows, byte-exact on Unix.
pub fn paths_equal(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

/// Whether `candidate` is strictly inside `root`, with the same platform rules
/// as [`paths_equal`]. Returns `false` for equal paths.
pub fn is_within(root: &Path, candidate: &Path) -> bool {
    let root = path_key(root);
    let candidate = path_key(candidate);
    candidate.len() > root.len()
        && candidate.starts_with(&root)
        && candidate[root.len()..].starts_with('/')
}

#[cfg(windows)]
fn path_key(path: &Path) -> String {
    let mut key = path.to_string_lossy().replace('\\', "/").to_lowercase();
    while key.len() > 1 && key.ends_with('/') {
        key.pop();
    }
    key
}

#[cfg(not(windows))]
fn path_key(path: &Path) -> String {
    let mut key = path.to_string_lossy().into_owned();
    while key.len() > 1 && key.ends_with('/') {
        key.pop();
    }
    key
}

/// Returns `true` if `id` is a valid slug for an instance, profile or mod.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && id
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && id
            .as_bytes()
            .last()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
}

/// Validates an identifier or returns [`Error::InvalidId`].
/// Returns `base`, or `base-2`, `base-3`… until the name is free in `dir`.
///
/// `extension` is appended when checking existence (for example `.toml`).
pub(crate) fn unique_name(dir: &Path, base: &str, extension: &str) -> String {
    let mut candidate = base.to_string();
    let mut counter = 2;
    while dir.join(format!("{candidate}{extension}")).exists() {
        candidate = format!("{base}-{counter}");
        counter += 1;
    }
    candidate
}

/// Rejects ids that are not lowercase slugs and returns the id.
pub fn validate_id(id: &str) -> Result<&str> {
    if is_valid_id(id) {
        Ok(id)
    } else {
        Err(Error::InvalidId(id.to_string()))
    }
}

/// Builds a slug from a human-readable name: lowercase ASCII letters, digits
/// and single hyphens. Returns `None` if nothing usable remains.
pub fn slugify(name: &str) -> Option<String> {
    let mut slug = String::new();
    let mut pending_hyphen = false;

    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_hyphen && !slug.is_empty() {
                slug.push('-');
            }
            pending_hyphen = false;
            slug.push(ch.to_ascii_lowercase());
        } else {
            pending_hyphen = true;
        }
    }

    if slug.is_empty() { None } else { Some(slug) }
}

/// Serde adapter for `Option<PathBuf>` stored with `/` separators.
pub mod optional_slash_path {
    use super::*;

    pub fn serialize<S>(
        path: &Option<PathBuf>,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match path {
            Some(path) => slash_path::serialize(path, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> std::result::Result<Option<PathBuf>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = Option::<String>::deserialize(deserializer)?;
        Ok(text.map(PathBuf::from))
    }
}

/// Serde adapter that stores paths with `/` separators and reads them back.
pub mod slash_path {
    use super::*;

    pub fn serialize<S>(path: &Path, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let text = path.to_str().ok_or_else(|| {
            <S::Error as serde::ser::Error>::custom(format!(
                "la ruta no es UTF-8: {}",
                path.display()
            ))
        })?;
        serializer.serialize_str(&text.replace('\\', "/"))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> std::result::Result<PathBuf, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        Ok(PathBuf::from(text))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn portable_flag_switches_data_root() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join(PORTABLE_FLAG), b"").unwrap();

        let root = data_root_with(tmp.path(), None).unwrap();

        assert_eq!(root, tmp.path().join("data"));
    }

    #[test]
    fn without_portable_flag_uses_the_default_base() {
        let tmp = tempdir().unwrap();
        let base = tmp.path().join("data-home");

        let root = data_root_with(tmp.path(), Some(base.clone())).unwrap();

        assert_eq!(root, base.join(APP_DIR));
    }

    #[test]
    fn missing_data_base_is_an_error() {
        let tmp = tempdir().unwrap();

        let result = data_root_with(tmp.path(), None);

        assert!(matches!(result, Err(Error::MissingDataDir)));
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_data_base_prefers_absolute_xdg() {
        let base = unix_data_base(
            Some(PathBuf::from("/home/user/.local/share")),
            Some(PathBuf::from("/home/user")),
        );

        assert_eq!(base, Some(PathBuf::from("/home/user/.local/share")));
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_data_base_ignores_relative_xdg() {
        let base = unix_data_base(
            Some(PathBuf::from("relative/share")),
            Some(PathBuf::from("/home/user")),
        );

        assert_eq!(base, Some(PathBuf::from("/home/user/.local/share")));
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_data_base_falls_back_to_home() {
        let base = unix_data_base(None, Some(PathBuf::from("/home/user")));

        assert_eq!(base, Some(PathBuf::from("/home/user/.local/share")));
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_data_base_is_none_without_environment() {
        assert_eq!(unix_data_base(None, None), None);
        assert_eq!(unix_data_base(None, Some(PathBuf::new())), None);
    }

    #[test]
    fn data_root_rejects_paths_without_parent() {
        let result = data_root(Path::new(""));

        assert!(matches!(result, Err(Error::InvalidExePath(_))));
    }

    #[test]
    fn safe_join_accepts_relative_paths() {
        let base = Path::new("C:/instance");

        let joined = safe_join(base, "www/js/plugins/BetterSaves.js").unwrap();

        assert_eq!(
            joined,
            base.join("www")
                .join("js")
                .join("plugins")
                .join("BetterSaves.js")
        );
    }

    #[test]
    fn safe_join_skips_current_dir_components() {
        let joined = safe_join(Path::new("base"), "./www/./data").unwrap();

        assert_eq!(joined, Path::new("base").join("www").join("data"));
    }

    #[test]
    fn safe_join_rejects_escapes() {
        for bad in ["../evil", "/absolute/path", "www/../../evil", ""] {
            let result = safe_join(Path::new("base"), bad);

            assert!(
                matches!(result, Err(Error::InvalidRelativePath(_))),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn safe_join_rejects_windows_prefixes() {
        for bad in [r"C:\evil", r"C:evil", r"\\server\share\evil"] {
            let result = safe_join(Path::new("base"), bad);

            assert!(
                matches!(result, Err(Error::InvalidRelativePath(_))),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn safe_join_treats_backslashes_as_separators_on_every_platform() {
        let joined = safe_join(Path::new("base"), r"www\js\plugins\a.js").unwrap();

        assert_eq!(
            joined,
            Path::new("base")
                .join("www")
                .join("js")
                .join("plugins")
                .join("a.js")
        );
    }

    #[test]
    fn safe_join_rejects_win32_name_semantics() {
        for bad in [
            ".. /evil.js",
            "www/.../evil.js",
            "www/...",
            "www/a:stream",
            "www/CON",
            "www/NUL.txt",
            "www/com1.log",
            "www/trailing.",
            "www/trailing ",
            "www/bad\x01name",
            "www/.. ",
        ] {
            let result = safe_join(Path::new("base"), bad);

            assert!(
                matches!(result, Err(Error::InvalidRelativePath(_))),
                "{bad} should be rejected"
            );
            assert!(validate_relative(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn safe_join_accepts_ordinary_and_unicode_names() {
        for good in [
            "www/js/plugins/BetterSaves.js",
            "www/data/Config.json",
            "www/img/acentuación ñ.png",
            "www/console.txt",
            "www/com10.txt",
            "www/.hidden",
        ] {
            assert!(validate_relative(good).is_ok(), "{good} should be accepted");
        }
    }

    #[cfg(windows)]
    #[test]
    fn paths_equal_ignores_case_and_slashes() {
        assert!(paths_equal(
            Path::new(r"C:\Games\Termina"),
            Path::new("c:/games/termina")
        ));
        assert!(!paths_equal(
            Path::new(r"C:\Games\Termina"),
            Path::new(r"C:\Games\Other")
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn paths_equal_is_case_sensitive() {
        assert!(paths_equal(
            Path::new("/games/Termina"),
            Path::new("/games/Termina/")
        ));
        assert!(!paths_equal(
            Path::new("/games/Termina"),
            Path::new("/games/termina")
        ));
        assert!(!paths_equal(
            Path::new("/games/Termina"),
            Path::new("/Games/Termina")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn is_within_follows_windows_rules() {
        let root = Path::new(r"C:\Data\instances\steam\savesets");

        assert!(is_within(
            root,
            Path::new("c:/data/instances/steam/savesets/original/saves")
        ));
        assert!(!is_within(
            root,
            Path::new(r"C:\Data\instances\steam\savesets-other\original")
        ));
        assert!(!is_within(root, root));
    }

    #[cfg(not(windows))]
    #[test]
    fn is_within_is_case_sensitive_on_unix() {
        let root = Path::new("/data/instances/steam/savesets");

        assert!(is_within(
            root,
            Path::new("/data/instances/steam/savesets/original")
        ));
        assert!(!is_within(
            root,
            Path::new("/data/instances/steam/SaveSets/original")
        ));
        assert!(!is_within(root, root));
    }

    #[test]
    fn slugify_builds_valid_ids() {
        assert_eq!(slugify("Termina (Steam)").as_deref(), Some("termina-steam"));
        assert_eq!(slugify("  Mi Juego 2  ").as_deref(), Some("mi-juego-2"));
        assert_eq!(slugify("--"), None);
        assert_eq!(slugify(""), None);
    }

    #[test]
    fn validates_ids() {
        assert!(is_valid_id("steam"));
        assert!(is_valid_id("profile-2"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("Mayus"));
        assert!(!is_valid_id("with space"));
        assert!(!is_valid_id("-leading"));
        assert!(!is_valid_id("trailing-"));
        assert!(!is_valid_id("../escape"));
    }

    #[test]
    fn write_atomic_replaces_existing_file() {
        let tmp = tempdir().unwrap();
        let file = tmp.path().join("config.toml");
        fs::write(&file, b"old").unwrap();

        write_atomic(&file, b"new").unwrap();

        assert_eq!(fs::read(&file).unwrap(), b"new");
    }
    #[test]
    fn unique_name_returns_the_base_when_free() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(unique_name(tmp.path(), "alpha", ".toml"), "alpha");
    }

    #[test]
    fn unique_name_adds_a_counter_on_collision() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("alpha.toml"), b"").unwrap();
        std::fs::write(tmp.path().join("alpha-2.toml"), b"").unwrap();
        assert_eq!(unique_name(tmp.path(), "alpha", ".toml"), "alpha-3");
    }
}
