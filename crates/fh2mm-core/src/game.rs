//! Game definitions (`games/<id>.toml`).
//!
//! Everything that used to be hard-coded for Fear & Hunger 2: Termina lives
//! here: the engine, where the game content starts, the executable, the save
//! folder, the files several mods edit together and the folders a mod may
//! replace. One definition is embedded in the binary; the user can add more
//! files under `<data_root>/games/`, and an external file with the same id
//! replaces the built-in one.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{EntityKind, Error, GameDefinitionError, Result};
use crate::paths;
use crate::toml_io;

/// Id of the embedded Fear & Hunger 2: Termina definition.
pub const FH2_TERMINA_ID: &str = "fh2-termina";
/// Steam AppID of Fear & Hunger 2: Termina (see the built-in definition).
pub const FH2_STEAM_APP_ID: u32 = 2_171_440;

const BUILTIN: &[(&str, &str)] = &[(
    FH2_TERMINA_ID,
    include_str!("../../../assets/games/fh2-termina.toml"),
)];

/// Directories a mod may replace inside the content root.
pub const DEFAULT_MOD_ROOTS: &[&str] = &["js", "data", "img", "audio", "fonts", "movies", "mods"];

/// Game engine, used both for detection and for locating its core script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    RpgmakerMv,
    RpgmakerMz,
    Rpgmaker2000_2003,
    RpgmakerXp,
    RpgmakerVx,
    RpgmakerVxAce,
    #[default]
    Other,
}

impl Engine {
    /// Catalog key describing the engine.
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::RpgmakerMv => "game.engine.mv",
            Self::RpgmakerMz => "game.engine.mz",
            Self::Rpgmaker2000_2003 => "game.engine.2000_2003",
            Self::RpgmakerXp => "game.engine.xp",
            Self::RpgmakerVx => "game.engine.vx",
            Self::RpgmakerVxAce => "game.engine.vx_ace",
            Self::Other => "game.engine.other",
        }
    }

    /// Core script of the engine, relative to `game_dir`.
    pub fn core_file(self, content_root: &str) -> Option<String> {
        match self {
            Self::RpgmakerMv => Some(join_relative(content_root, "js/rpg_core.js")),
            Self::RpgmakerMz => Some(join_relative(content_root, "js/rmmz_core.js")),
            Self::Rpgmaker2000_2003
            | Self::RpgmakerXp
            | Self::RpgmakerVx
            | Self::RpgmakerVxAce
            | Self::Other => None,
        }
    }
}

/// Contents of `games/<id>.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub engine: Engine,
    /// Folder that holds the game content; empty for games whose content is
    /// directly under `game_dir` (RPG Maker MZ).
    #[serde(default)]
    pub content_root: String,
    /// Executable, relative to `game_dir`.
    #[serde(default)]
    pub exe: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<u32>,
    /// Save folder, relative to `game_dir`.
    #[serde(default)]
    pub save_dir: String,
    /// Files several mods edit together (relative to `game_dir`).
    #[serde(default)]
    pub managed_files: Vec<String>,
    /// Folders a mod may replace, relative to `content_root`.
    #[serde(default)]
    pub mod_roots: Vec<String>,
    /// Extra arguments passed to the executable.
    #[serde(default)]
    pub launch_args: Vec<String>,
}

impl GameDefinition {
    /// Shared plugin registry, relative to `game_dir`.
    pub fn plugins_js(&self) -> String {
        join_relative(&self.content_root, "js/plugins.js")
    }

    /// Plugin folder, relative to `game_dir`, with a trailing slash.
    pub fn plugin_dir(&self) -> String {
        format!("{}/", join_relative(&self.content_root, "js/plugins"))
    }

    /// Engine core script, relative to `game_dir`.
    pub fn core_file(&self) -> Option<String> {
        self.engine.core_file(&self.content_root)
    }

    /// Absolute save folder inside a game installation.
    pub fn save_path(&self, game_dir: &Path) -> Result<PathBuf> {
        paths::safe_join(game_dir, &self.save_dir)
    }

    /// `true` if `relative` (from `game_dir`) belongs to the save folder.
    pub fn is_save_path(&self, relative: &str) -> bool {
        let path = normalize(relative).to_lowercase();
        let dir = normalize(&self.save_dir).to_lowercase();
        if dir.is_empty() {
            return false;
        }
        path == dir || path.starts_with(&format!("{dir}/"))
    }

    /// `true` if `relative` is one of the files managed together.
    pub fn is_managed(&self, relative: &str) -> bool {
        let path = normalize(relative);
        self.managed_files
            .iter()
            .any(|file| normalize(file).eq_ignore_ascii_case(&path))
    }

    /// `true` when `game_dir` looks like this game's installation.
    pub fn matches_folder(&self, game_dir: &Path) -> bool {
        if !game_dir.is_dir() {
            return false;
        }
        match self.core_file() {
            Some(file) => paths::safe_join(game_dir, &file).is_ok_and(|path| path.is_file()),
            None => true,
        }
    }

    /// Checks that every relative path is safe and the required fields exist.
    pub fn validate(&self) -> Result<()> {
        paths::validate_id(&self.id)?;
        if self.name.trim().is_empty() {
            return Err(Error::InvalidName(self.name.clone()));
        }
        require_relative("exe", &self.exe)?;
        require_relative("save_dir", &self.save_dir)?;
        if !self.content_root.trim().is_empty() {
            require_relative("content_root", &self.content_root)?;
        }
        for value in &self.managed_files {
            require_relative("managed_files", value)?;
        }
        for value in &self.mod_roots {
            require_relative("mod_roots", value)?;
        }
        Ok(())
    }

    /// Writes the definition under `<data_root>/games/<id>.toml`.
    pub fn write(&self, data_root: &Path) -> Result<()> {
        self.validate()?;
        let dir = paths::games_dir(data_root);
        paths::ensure_dir(&dir)?;
        toml_io::write(&dir.join(format!("{}.toml", self.id)), self)
    }
}

/// Returns the embedded definition with `id`, if it exists.
pub fn builtin(id: &str) -> Option<GameDefinition> {
    BUILTIN
        .iter()
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(id))
        .and_then(|(_, text)| toml::from_str::<GameDefinition>(text).ok())
}

/// Lists built-in and external definitions, sorted by id. An external file
/// with the same id as a built-in one replaces it. Invalid external files are
/// skipped (and logged) so one bad draft does not hide the others.
pub fn list(data_root: &Path) -> Result<Vec<GameDefinition>> {
    let mut map: BTreeMap<String, GameDefinition> = BTreeMap::new();
    for (id, text) in BUILTIN {
        match toml::from_str::<GameDefinition>(text) {
            Ok(definition) => {
                map.insert(definition.id.clone(), definition);
            }
            Err(err) => tracing::warn!(game = id, %err, "invalid built-in game definition"),
        }
    }

    let dir = paths::games_dir(data_root);
    if dir.is_dir() {
        let entries = fs::read_dir(&dir).map_err(|source| Error::io(&dir, source))?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::io(&dir, source))?;
            let path = entry.path();
            let is_toml = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
            if !is_toml {
                continue;
            }
            match toml_io::read::<GameDefinition>(&path) {
                Ok(definition) => {
                    map.insert(definition.id.clone(), definition);
                }
                Err(err) => tracing::warn!(path = %path.display(), %err, "invalid game definition"),
            }
        }
    }

    Ok(map.into_values().collect())
}

/// Loads a definition by id: the external file first, then the built-in one.
pub fn load(data_root: &Path, id: &str) -> Result<GameDefinition> {
    paths::validate_id(id)?;
    let external = paths::games_dir(data_root).join(format!("{id}.toml"));
    if external.is_file() {
        let definition: GameDefinition = toml_io::read(&external)?;
        definition.validate()?;
        if !definition.id.eq_ignore_ascii_case(id) {
            return Err(Error::GameDefinition(GameDefinitionError::WrongId {
                file: external.display().to_string(),
                found: definition.id.clone(),
                expected: id.to_string(),
            }));
        }
        return Ok(definition);
    }
    if let Some(definition) = builtin(id) {
        return Ok(definition);
    }
    Err(Error::NotFound {
        kind: EntityKind::Game,
        id: id.to_string(),
    })
}

/// Detects the engine by looking for its core script, scripts folder or RGSS
/// runtime libraries.
pub fn detect_engine(game_dir: &Path) -> Engine {
    if has_file_ci(game_dir, "www/js/rpg_core.js") || has_file_ci(game_dir, "js/rpg_core.js") {
        return Engine::RpgmakerMv;
    }
    if has_file_ci(game_dir, "js/rmmz_core.js") {
        return Engine::RpgmakerMz;
    }
    if has_file_ci(game_dir, "data/scripts.rvdata2")
        || has_root_file(game_dir, |name| {
            name.starts_with("rgss3") || name.ends_with(".rgss3a")
        })
    {
        return Engine::RpgmakerVxAce;
    }
    if has_file_ci(game_dir, "data/scripts.rvdata")
        || has_root_file(game_dir, |name| {
            name.starts_with("rgss2") || name.starts_with("rgss200") || name.ends_with(".rgss2a")
        })
    {
        return Engine::RpgmakerVx;
    }
    if has_file_ci(game_dir, "data/scripts.rxdata")
        || has_root_file(game_dir, |name| {
            name.starts_with("rgss1") || name.ends_with(".rgssad") || name.ends_with(".rgss1a")
        })
    {
        return Engine::RpgmakerXp;
    }
    if has_file_ci(game_dir, "RPG_RT.exe") && has_file_ci(game_dir, "RPG_RT.ldb") {
        return Engine::Rpgmaker2000_2003;
    }
    Engine::Other
}

/// Case-insensitive check of a relative file path, also on Linux exports.
fn has_file_ci(dir: &Path, relative: &str) -> bool {
    let mut current = dir.to_path_buf();
    for part in relative.split('/') {
        let Ok(entries) = fs::read_dir(&current) else {
            return false;
        };
        let found = entries.filter_map(|entry| entry.ok()).find(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(part))
        });
        let Some(found) = found else {
            return false;
        };
        current = found.path();
    }
    current.is_file()
}

/// Checks whether a file in `game_dir` (lowercased name) matches `predicate`.
fn has_root_file(dir: &Path, predicate: impl Fn(&str) -> bool) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(|entry| entry.ok()).any(|entry| {
        entry.file_type().is_ok_and(|kind| kind.is_file())
            && entry
                .file_name()
                .to_str()
                .is_some_and(|name| predicate(&name.to_ascii_lowercase()))
    })
}

/// Builds an editable draft definition for the game installed in `game_dir`,
/// reusing a known definition when the folder and executable match one.
pub fn detect(data_root: &Path, game_dir: &Path) -> Result<GameDefinition> {
    let mut draft = draft(game_dir);
    if let Some(existing) = matching(data_root, &draft)? {
        return Ok(existing);
    }
    draft.id = free_id(data_root, &draft.id)?;
    Ok(draft)
}

/// Builds a draft without consulting the stored definitions.
pub fn draft(game_dir: &Path) -> GameDefinition {
    let engine = detect_engine(game_dir);
    let content_root = match engine {
        Engine::RpgmakerMv => "www".to_string(),
        _ => String::new(),
    };
    let save_dir = match engine {
        Engine::RpgmakerMv => "www/save".to_string(),
        _ => "save".to_string(),
    };
    let managed_files = match engine {
        Engine::RpgmakerMv => vec![
            join_relative(&content_root, "js/plugins.js"),
            join_relative(&content_root, "index.html"),
        ],
        Engine::RpgmakerMz => vec!["js/plugins.js".to_string(), "index.html".to_string()],
        _ => Vec::new(),
    };
    let name = game_dir
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Game")
        .to_string();
    let id = paths::slugify(&name).unwrap_or_else(|| "game".to_string());

    GameDefinition {
        id,
        name,
        engine,
        content_root,
        exe: detect_exe(game_dir),
        steam_app_id: None,
        save_dir,
        managed_files,
        mod_roots: DEFAULT_MOD_ROOTS
            .iter()
            .map(|root| (*root).to_string())
            .collect(),
        launch_args: Vec::new(),
    }
}

fn matching(data_root: &Path, draft: &GameDefinition) -> Result<Option<GameDefinition>> {
    for definition in list(data_root)? {
        if definition.engine == draft.engine
            && definition
                .content_root
                .eq_ignore_ascii_case(&draft.content_root)
            && definition.exe.eq_ignore_ascii_case(&draft.exe)
        {
            return Ok(Some(definition));
        }
    }
    Ok(None)
}

fn free_id(data_root: &Path, base: &str) -> Result<String> {
    let taken: Vec<String> = list(data_root)?
        .into_iter()
        .map(|definition| definition.id.to_lowercase())
        .collect();
    if !taken.iter().any(|id| id == base) {
        return Ok(base.to_string());
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base}-{counter}");
        if !taken.iter().any(|id| id == &candidate) {
            return Ok(candidate);
        }
        counter += 1;
    }
}

/// Picks the game executable: `Game.exe` when present, otherwise the first
/// `.exe` that is not part of the NW.js runtime.
fn detect_exe(game_dir: &Path) -> String {
    if game_dir.join("Game.exe").is_file() {
        return "Game.exe".to_string();
    }
    let mut candidates: Vec<String> = fs::read_dir(game_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| name.to_ascii_lowercase().ends_with(".exe"))
        .filter(|name| {
            !matches!(
                name.to_ascii_lowercase().as_str(),
                "nw.exe" | "node.exe" | "ffmpeg.exe" | "crashpad_handler.exe" | "steam.exe"
            )
        })
        .collect();
    candidates.sort_by_key(|name| name.to_ascii_lowercase());
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| "Game.exe".to_string())
}

fn require_relative(field: &'static str, value: &str) -> Result<()> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Error::GameDefinition(GameDefinitionError::EmptyField {
            field,
        }));
    }
    paths::safe_join(Path::new("."), trimmed)
        .map(|_| ())
        .map_err(|_| {
            Error::GameDefinition(GameDefinitionError::UnsafeRelative {
                field,
                value: value.to_string(),
            })
        })
}

fn join_relative(root: &str, rest: &str) -> String {
    let root = root.replace('\\', "/");
    let root = root.trim_matches('/');
    if root.is_empty() {
        rest.to_string()
    } else {
        format!("{root}/{rest}")
    }
}

fn normalize(value: &str) -> String {
    value.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn setup() -> (TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        fs::create_dir_all(&data_root).unwrap();
        (tmp, data_root)
    }

    fn make_mv_game(dir: &Path) {
        fs::create_dir_all(dir.join("www/js")).unwrap();
        fs::write(dir.join("www/js/rpg_core.js"), b"// mv core").unwrap();
        fs::write(dir.join("Game.exe"), b"exe").unwrap();
    }

    fn make_mz_game(dir: &Path) {
        fs::create_dir_all(dir.join("js")).unwrap();
        fs::write(dir.join("js/rmmz_core.js"), b"// mz core").unwrap();
        fs::write(dir.join("Game.exe"), b"exe").unwrap();
    }

    #[test]
    fn builtin_definition_is_valid() {
        let definition = builtin(FH2_TERMINA_ID).unwrap();

        definition.validate().unwrap();
        assert_eq!(definition.engine, Engine::RpgmakerMv);
        assert_eq!(definition.content_root, "www");
        assert_eq!(definition.exe, "Game.exe");
        assert_eq!(definition.steam_app_id, Some(FH2_STEAM_APP_ID));
        assert_eq!(definition.save_dir, "www/save");
        assert_eq!(definition.plugins_js(), "www/js/plugins.js");
        assert!(definition.is_managed("www/index.html"));
        assert!(definition.is_save_path("www/save/file1.rpgsave"));
        assert!(!definition.is_save_path("www/save.7z"));
    }

    #[test]
    fn detects_mv_installation() {
        let (tmp, _data_root) = setup();
        let game_dir = tmp.path().join("Some MV Game");
        make_mv_game(&game_dir);

        let definition = draft(&game_dir);

        assert_eq!(definition.engine, Engine::RpgmakerMv);
        assert_eq!(definition.content_root, "www");
        assert_eq!(definition.save_dir, "www/save");
        assert_eq!(definition.exe, "Game.exe");
        assert!(
            definition
                .managed_files
                .contains(&"www/js/plugins.js".to_string())
        );
        assert_eq!(definition.plugins_js(), "www/js/plugins.js");
        assert_eq!(
            definition.save_path(&game_dir).unwrap(),
            game_dir.join("www/save")
        );
    }

    #[test]
    fn detects_mz_installation() {
        let (tmp, _data_root) = setup();
        let game_dir = tmp.path().join("Some MZ Game");
        make_mz_game(&game_dir);

        let definition = draft(&game_dir);

        assert_eq!(definition.engine, Engine::RpgmakerMz);
        assert_eq!(definition.content_root, "");
        assert_eq!(definition.save_dir, "save");
        assert_eq!(definition.exe, "Game.exe");
        assert!(
            definition
                .managed_files
                .contains(&"js/plugins.js".to_string())
        );
        assert_eq!(definition.plugins_js(), "js/plugins.js");
        assert_eq!(definition.core_file().as_deref(), Some("js/rmmz_core.js"));
        assert_eq!(
            definition.save_path(&game_dir).unwrap(),
            game_dir.join("save")
        );
    }

    #[test]
    fn detects_legacy_rpg_maker_engines() {
        let tmp = tempfile::tempdir().unwrap();

        let mv_no_www = tmp.path().join("mv");
        fs::create_dir_all(mv_no_www.join("js")).unwrap();
        fs::write(mv_no_www.join("js/rpg_core.js"), b"// mv").unwrap();
        assert_eq!(detect_engine(&mv_no_www), Engine::RpgmakerMv);

        let xp = tmp.path().join("xp");
        fs::create_dir_all(xp.join("Data")).unwrap();
        fs::write(xp.join("Data/Scripts.rxdata"), b"x").unwrap();
        assert_eq!(detect_engine(&xp), Engine::RpgmakerXp);

        let vx = tmp.path().join("vx");
        fs::create_dir_all(vx.join("Data")).unwrap();
        fs::write(vx.join("Data/Scripts.rvdata"), b"x").unwrap();
        assert_eq!(detect_engine(&vx), Engine::RpgmakerVx);

        let vx_ace = tmp.path().join("vxace");
        fs::create_dir_all(vx_ace.join("Data")).unwrap();
        fs::write(vx_ace.join("Data/Scripts.rvdata2"), b"x").unwrap();
        assert_eq!(detect_engine(&vx_ace), Engine::RpgmakerVxAce);

        let vx_ace_dll = tmp.path().join("vxace-dll");
        fs::create_dir_all(&vx_ace_dll).unwrap();
        fs::write(vx_ace_dll.join("RGSS301.dll"), b"dll").unwrap();
        assert_eq!(detect_engine(&vx_ace_dll), Engine::RpgmakerVxAce);

        let rpg_rt = tmp.path().join("rt");
        fs::create_dir_all(&rpg_rt).unwrap();
        fs::write(rpg_rt.join("RPG_RT.exe"), b"exe").unwrap();
        fs::write(rpg_rt.join("RPG_RT.ldb"), b"ldb").unwrap();
        assert_eq!(detect_engine(&rpg_rt), Engine::Rpgmaker2000_2003);

        let unknown = tmp.path().join("unknown");
        fs::create_dir_all(&unknown).unwrap();
        assert_eq!(detect_engine(&unknown), Engine::Other);
    }

    #[test]
    fn legacy_engines_expose_translated_keys_and_no_core_file() {
        for (engine, key) in [
            (Engine::Rpgmaker2000_2003, "game.engine.2000_2003"),
            (Engine::RpgmakerXp, "game.engine.xp"),
            (Engine::RpgmakerVx, "game.engine.vx"),
            (Engine::RpgmakerVxAce, "game.engine.vx_ace"),
        ] {
            assert_eq!(engine.i18n_key(), key);
            assert_eq!(engine.core_file(""), None);
        }
    }

    #[test]
    fn detect_reuses_matching_builtin_definition() {
        let (tmp, data_root) = setup();
        let game_dir = tmp.path().join("Fear & Hunger 2 Termina");
        make_mv_game(&game_dir);

        let definition = detect(&data_root, &game_dir).unwrap();

        assert_eq!(definition.id, FH2_TERMINA_ID);
        assert_eq!(definition.steam_app_id, Some(FH2_STEAM_APP_ID));
    }

    #[test]
    fn saves_and_loads_external_definition() {
        let (tmp, data_root) = setup();
        let game_dir = tmp.path().join("My MZ Game");
        make_mz_game(&game_dir);
        let mut definition = draft(&game_dir);
        definition.id = "my-mz-game".to_string();

        definition.write(&data_root).unwrap();
        let loaded = load(&data_root, "my-mz-game").unwrap();

        assert_eq!(loaded, definition);
        assert!(
            paths::games_dir(&data_root)
                .join("my-mz-game.toml")
                .is_file()
        );
    }

    #[test]
    fn external_definition_replaces_builtin_with_same_id() {
        let (tmp, data_root) = setup();
        let _ = tmp;
        let mut definition = builtin(FH2_TERMINA_ID).unwrap();
        definition.name = "Renamed".to_string();

        definition.write(&data_root).unwrap();
        let listed = list(&data_root).unwrap();

        let found = listed
            .iter()
            .find(|item| item.id == FH2_TERMINA_ID)
            .unwrap();
        assert_eq!(found.name, "Renamed");
    }

    #[test]
    fn rejects_unsafe_relative_paths() {
        let definition = GameDefinition {
            id: "bad".to_string(),
            name: "Bad".to_string(),
            engine: Engine::Other,
            content_root: String::new(),
            exe: "Game.exe".to_string(),
            steam_app_id: None,
            save_dir: "../escape".to_string(),
            managed_files: Vec::new(),
            mod_roots: Vec::new(),
            launch_args: Vec::new(),
        };

        assert!(matches!(
            definition.validate(),
            Err(Error::GameDefinition(_))
        ));
    }

    #[test]
    fn unknown_game_is_not_found() {
        let (_tmp, data_root) = setup();

        let result = load(&data_root, "nope");

        assert!(matches!(
            result,
            Err(Error::NotFound {
                kind: EntityKind::Game,
                ..
            })
        ));
    }
}
