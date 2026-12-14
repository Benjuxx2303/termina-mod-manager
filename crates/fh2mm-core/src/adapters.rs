//! Adapters for files that several mods need to edit together.
//!
//! RPG Maker MV only loads the plugin files registered in `$plugins` inside
//! `www/js/plugins.js`. A mod that adds `www/js/plugins/Foo.js` therefore also
//! needs an entry in that shared file. Instead of replacing it, the adapter
//! merges the entries of the enabled mods into the original list, leaving the
//! entries of the game and of other tools untouched.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Warning;
use crate::error::{Error, OperationError, Result};
use crate::game::GameDefinition;
use crate::modpack::{Mod, ModKind};
use crate::paths;

/// Mod id recorded in the manifest for generated files.
pub const MOD_ID: &str = "fh2mm-adapter";

/// Persistent adapter state, stored in `state/adapters.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterState {
    /// Original `plugins.js` captured the first time the file was managed.
    #[serde(default)]
    pub plugins_base: Option<String>,
}

/// One file produced by an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub path: String,
    pub content: Vec<u8>,
    pub hash: String,
}

/// Result of [`prepare`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub files: Vec<GeneratedFile>,
    pub state: AdapterState,
    pub warnings: Vec<Warning>,
}

/// Maps a file of a mod to its destination inside `game_dir`.
///
/// Plugin-only mods whose archive has no content root prefix carry files such
/// as `Foo.js`; RPG Maker expects them in `<content_root>/js/plugins/`.
pub fn target_path(kind: ModKind, path: &str, game: &GameDefinition) -> String {
    if kind == ModKind::Plugin && is_bare_js(path) {
        if path.eq_ignore_ascii_case("plugins.js") {
            game.plugins_js()
        } else {
            format!("{}{path}", game.plugin_dir())
        }
    } else {
        path.to_string()
    }
}

/// Returns whether `path` is the shared plugin registry, which the adapter
/// generates instead of deploying as a normal file.
pub fn is_plugins_js(path: &str, game: &GameDefinition) -> bool {
    path.replace('\\', "/")
        .eq_ignore_ascii_case(&game.plugins_js())
}

/// Builds the generated files for the enabled mods of a profile.
///
/// `instance_dir` holds the adapter state of this installation; `library_dir`
/// holds the mod files of the game. `base_override` points at the original
/// `plugins.js` in the backup directory when a previous deployment had already
/// replaced it with a mod file.
pub fn prepare(
    instance_dir: &Path,
    library_dir: &Path,
    game_dir: &Path,
    game: &GameDefinition,
    mods: &[Mod],
    base_override: Option<&Path>,
) -> Result<Output> {
    let state = load_state(instance_dir)?;
    let mut auto_names: Vec<String> = Vec::new();
    let mut explicit_entries: Vec<Value> = Vec::new();
    let mut has_contributions = false;

    for installed in mods {
        let files_dir = paths::mod_files_dir(&paths::mod_dir(library_dir, &installed.id));
        for file in &installed.files {
            let target = target_path(installed.kind, &file.path, game);
            if is_plugins_js(&target, game) {
                has_contributions = true;
                let source = paths::safe_join(&files_dir, &file.path)?;
                explicit_entries.extend(read_mod_entries(&source)?);
                continue;
            }
            if let Some(name) = plugin_name(&target, game) {
                has_contributions = true;
                if !auto_names.iter().any(|existing| existing == &name) {
                    auto_names.push(name);
                }
            }
        }
    }

    if !has_contributions {
        return Ok(Output::default());
    }

    let plugins_js = game.plugins_js();
    let (base_text, captured) = match &state.plugins_base {
        Some(text) => (Some(text.clone()), false),
        None => (read_base(game_dir, game, base_override)?, true),
    };
    let (entries, span) = match &base_text {
        Some(text) => {
            let (open, close, entries) = parse_plugins(text, &plugins_js)?;
            (entries, Some((open, close)))
        }
        None => (Vec::new(), None),
    };

    let mut warnings = Vec::new();
    let merged = merge_entries(entries, explicit_entries, auto_names, &mut warnings);
    let content = render(&base_text, span, &merged)?;
    let hash = blake3::hash(content.as_bytes()).to_hex().to_string();
    let new_state = if captured {
        AdapterState {
            plugins_base: base_text,
        }
    } else {
        state
    };

    Ok(Output {
        files: vec![GeneratedFile {
            path: plugins_js,
            content: content.into_bytes(),
            hash,
        }],
        state: new_state,
        warnings,
    })
}

/// Loads the adapter state, returning defaults when it does not exist yet.
pub fn load_state(instance_dir: &Path) -> Result<AdapterState> {
    let file = paths::adapters_file(instance_dir);
    if !file.is_file() {
        return Ok(AdapterState::default());
    }
    let bytes = fs::read(&file).map_err(|source| Error::io(&file, source))?;
    serde_json::from_slice(&bytes).map_err(|source| Error::JsonDeserialize {
        path: file.clone(),
        source,
    })
}

/// Saves the adapter state, removing the file when there is nothing to keep.
pub fn save_state(instance_dir: &Path, state: &AdapterState) -> Result<()> {
    if state.plugins_base.is_none() {
        return remove_state(instance_dir);
    }

    let file = paths::adapters_file(instance_dir);
    if let Some(parent) = file.parent() {
        paths::ensure_dir(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(state).map_err(|source| Error::JsonSerialize {
        path: file.clone(),
        source,
    })?;
    paths::write_atomic(&file, &bytes)
}

/// Forgets the adapter state, e.g. after restoring the original files.
pub fn remove_state(instance_dir: &Path) -> Result<()> {
    let file = paths::adapters_file(instance_dir);
    match fs::remove_file(&file) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::io(&file, error)),
    }
}

fn read_base(
    game_dir: &Path,
    game: &GameDefinition,
    base_override: Option<&Path>,
) -> Result<Option<String>> {
    if let Some(path) = base_override
        && path.is_file()
    {
        return read_text(path).map(Some);
    }
    let game_file = paths::safe_join(game_dir, &game.plugins_js())?;
    if game_file.is_file() {
        read_text(&game_file).map(Some)
    } else {
        Ok(None)
    }
}

fn read_mod_entries(source: &Path) -> Result<Vec<Value>> {
    let text = read_text(source)?;
    let (_, _, entries) = parse_plugins(&text, &source.display().to_string())?;
    for entry in &entries {
        if entry.get("name").and_then(Value::as_str).is_none() {
            return Err(Error::InvalidOperation(
                OperationError::PluginEntryWithoutName {
                    origin: source.display().to_string(),
                },
            ));
        }
    }
    Ok(entries)
}

fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|source| Error::io(path, source))
}

fn is_bare_js(path: &str) -> bool {
    !path.contains(['/', '\\']) && path.to_ascii_lowercase().ends_with(".js")
}

fn plugin_name(target: &str, game: &GameDefinition) -> Option<String> {
    let normalized = target.replace('\\', "/");
    let plugin_dir = game.plugin_dir().to_lowercase();
    let rest = normalized.to_lowercase();
    let rest = rest.strip_prefix(&plugin_dir)?;
    if rest.contains('/') || !rest.ends_with(".js") {
        return None;
    }
    normalized
        .rsplit('/')
        .next()
        .and_then(|file| file.rsplit_once('.'))
        .map(|(stem, _)| stem.to_string())
}

fn parse_plugins(text: &str, origin: &str) -> Result<(usize, usize, Vec<Value>)> {
    let marker = text.find("$plugins").ok_or_else(|| {
        Error::InvalidOperation(OperationError::PluginsListMissing {
            origin: origin.to_string(),
        })
    })?;
    let open = marker
        + text[marker..].find('[').ok_or_else(|| {
            Error::InvalidOperation(OperationError::PluginsListMissing {
                origin: origin.to_string(),
            })
        })?;
    let close = text.rfind(']').ok_or_else(|| {
        Error::InvalidOperation(OperationError::PluginsListMissing {
            origin: origin.to_string(),
        })
    })?;
    if close <= open {
        return Err(Error::InvalidOperation(
            OperationError::PluginsListMissing {
                origin: origin.to_string(),
            },
        ));
    }

    let body = &text[open..=close];
    let entries = serde_json::from_str::<Vec<Value>>(body).map_err(|source| {
        Error::InvalidOperation(OperationError::PluginsListParse {
            origin: origin.to_string(),
            message: source.to_string(),
        })
    })?;
    Ok((open, close, entries))
}

fn merge_entries(
    base: Vec<Value>,
    explicit: Vec<Value>,
    auto_names: Vec<String>,
    warnings: &mut Vec<Warning>,
) -> Vec<Value> {
    let mut entries = base;
    let mut index: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (position, entry) in entries.iter().enumerate() {
        if let Some(name) = entry.get("name").and_then(Value::as_str) {
            index.entry(name.to_string()).or_insert(position);
        }
    }

    for entry in explicit {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        match index.get(name) {
            Some(&position) => entries[position] = entry,
            None => {
                index.insert(name.to_string(), entries.len());
                entries.push(entry);
            }
        }
    }

    for name in auto_names {
        if index.contains_key(&name) {
            continue;
        }
        if name.contains('"') {
            warnings.push(Warning::AdapterOddPluginName { name: name.clone() });
        }
        index.insert(name.clone(), entries.len());
        entries.push(default_entry(&name));
    }

    entries
}

fn default_entry(name: &str) -> Value {
    let mut map = Map::new();
    map.insert("name".to_string(), Value::String(name.to_string()));
    map.insert("status".to_string(), Value::Bool(true));
    map.insert("description".to_string(), Value::String(String::new()));
    map.insert("parameters".to_string(), Value::Object(Map::new()));
    Value::Object(map)
}

fn render(
    base: &Option<String>,
    span: Option<(usize, usize)>,
    entries: &[Value],
) -> Result<String> {
    let mut body = String::from("[\n");
    if !entries.is_empty() {
        let items = entries
            .iter()
            .map(|entry| {
                serde_json::to_string(entry).map_err(|source| {
                    Error::InvalidOperation(OperationError::PluginsListWrite {
                        message: source.to_string(),
                    })
                })
            })
            .collect::<Result<Vec<_>>>()?;
        body.push_str(&items.join(",\n"));
        body.push('\n');
    }
    body.push(']');

    Ok(match (base, span) {
        (Some(text), Some((open, close))) => {
            format!("{}{}{}", &text[..open], body, &text[close + 1..])
        }
        _ => format!("var $plugins =\n{body};\n"),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    const PLUGINS_JS: &str = "www/js/plugins.js";

    fn game() -> GameDefinition {
        crate::game::builtin(crate::game::FH2_TERMINA_ID).unwrap()
    }

    fn setup() -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let instance_dir = tmp.path().join("instance");
        let game_dir = tmp.path().join("game");
        fs::create_dir_all(game_dir.join("www/js/plugins")).unwrap();
        (tmp, instance_dir, game_dir)
    }

    fn install_mod(instance_dir: &Path, id: &str, kind: ModKind, files: &[(&str, &[u8])]) -> Mod {
        let mod_dir = paths::mod_dir(instance_dir, id);
        let files_dir = paths::mod_files_dir(&mod_dir);
        let mut mod_files = Vec::new();
        for (relative, data) in files {
            let target = paths::safe_join(&files_dir, relative).unwrap();
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(&target, data).unwrap();
            mod_files.push(crate::modpack::ModFile {
                path: relative.to_string(),
                hash: blake3::hash(data).to_hex().to_string(),
            });
        }
        let installed = Mod {
            id: id.to_string(),
            name: id.to_string(),
            version: String::new(),
            source_archive: None,
            imported_at: String::new(),
            notes: String::new(),
            kind,
            ignored_files: Vec::new(),
            files: mod_files,
        };
        installed.write_to(&mod_dir).unwrap();
        installed
    }

    const ORIGINAL: &str = "// header\nvar $plugins =\n[\n{\"name\":\"Original\",\"status\":true,\"description\":\"\",\"parameters\":{}},\n{\"name\":\"OtherTool\",\"status\":false,\"description\":\"keep\",\"parameters\":{\"x\":\"1\"}}\n];\n";

    fn write_original(game_dir: &Path) {
        fs::write(game_dir.join(PLUGINS_JS), ORIGINAL).unwrap();
    }

    fn names(content: &str) -> Vec<String> {
        let (_, _, entries) = parse_plugins(content, "test").unwrap();
        entries
            .iter()
            .map(|entry| entry["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn registers_new_plugins_preserving_existing_entries() {
        let (_tmp, instance_dir, game_dir) = setup();
        write_original(&game_dir);
        let plugin = install_mod(
            &instance_dir,
            "alpha",
            ModKind::Plugin,
            &[("www/js/plugins/Alpha.js", b"// alpha")],
        );

        let output = prepare(
            &instance_dir,
            &instance_dir,
            &game_dir,
            &game(),
            &[plugin],
            None,
        )
        .unwrap();

        assert_eq!(output.files.len(), 1);
        let content = String::from_utf8(output.files[0].content.clone()).unwrap();
        assert_eq!(names(&content), ["Original", "OtherTool", "Alpha"]);
        assert!(content.starts_with("// header\nvar $plugins ="));
        let (_, _, entries) = parse_plugins(&content, "test").unwrap();
        assert_eq!(entries[1]["description"], "keep");
        assert_eq!(entries[1]["status"], false);
        assert_eq!(entries[2]["status"], true);
        assert_eq!(
            output.files[0].hash,
            blake3::hash(output.files[0].content.as_slice())
                .to_hex()
                .to_string()
        );
        assert_eq!(output.state.plugins_base.as_deref(), Some(ORIGINAL));
    }

    #[test]
    fn merges_entries_from_a_mod_plugins_js() {
        let (_tmp, instance_dir, game_dir) = setup();
        write_original(&game_dir);
        let plugin_js = br#"var $plugins = [{"name":"Alpha","status":false,"description":"from mod","parameters":{"speed":"2"}}];"#;
        let plugin = install_mod(
            &instance_dir,
            "alpha",
            ModKind::Overhaul,
            &[
                ("www/js/plugins/Alpha.js", b"// alpha"),
                ("www/js/plugins.js", plugin_js),
            ],
        );

        let output = prepare(
            &instance_dir,
            &instance_dir,
            &game_dir,
            &game(),
            &[plugin],
            None,
        )
        .unwrap();
        let content = String::from_utf8(output.files[0].content.clone()).unwrap();
        let (_, _, entries) = parse_plugins(&content, "test").unwrap();

        let alpha = entries
            .iter()
            .find(|entry| entry["name"] == "Alpha")
            .unwrap();
        assert_eq!(alpha["status"], false);
        assert_eq!(alpha["description"], "from mod");
        assert_eq!(alpha["parameters"]["speed"], "2");
        assert_eq!(names(&content).len(), 3);
    }

    #[test]
    fn keeps_the_captured_base_on_later_runs() {
        let (_tmp, instance_dir, game_dir) = setup();
        write_original(&game_dir);
        let alpha = install_mod(
            &instance_dir,
            "alpha",
            ModKind::Plugin,
            &[("www/js/plugins/Alpha.js", b"// alpha")],
        );
        let first = prepare(
            &instance_dir,
            &instance_dir,
            &game_dir,
            &game(),
            std::slice::from_ref(&alpha),
            None,
        )
        .unwrap();
        let state = first.state.clone();
        save_state(&instance_dir, &state).unwrap();
        // The game file now looks like our output; the stored base must still
        // be used so removing the mod drops its entry.
        fs::write(game_dir.join(PLUGINS_JS), first.files[0].content.clone()).unwrap();

        let second = prepare(
            &instance_dir,
            &instance_dir,
            &game_dir,
            &game(),
            &[alpha],
            None,
        )
        .unwrap();
        assert_eq!(second.state, state);
        let content = String::from_utf8(second.files[0].content.clone()).unwrap();
        assert_eq!(names(&content), ["Original", "OtherTool", "Alpha"]);

        let empty = prepare(&instance_dir, &instance_dir, &game_dir, &game(), &[], None).unwrap();
        assert!(empty.files.is_empty());
        assert_eq!(empty.state, AdapterState::default());
    }

    #[test]
    fn maps_flat_plugin_mods_into_js_plugins() {
        assert_eq!(
            target_path(ModKind::Plugin, "Flat.js", &game()),
            "www/js/plugins/Flat.js"
        );
        assert_eq!(
            target_path(ModKind::Plugin, "www/js/plugins/Foo.js", &game()),
            "www/js/plugins/Foo.js"
        );
        assert_eq!(
            target_path(ModKind::Overhaul, "Flat.js", &game()),
            "Flat.js"
        );
        assert_eq!(
            target_path(ModKind::Plugin, "www/mods/Foo.js", &game()),
            "www/mods/Foo.js"
        );
        assert_eq!(
            target_path(ModKind::Plugin, "plugins.js", &game()),
            PLUGINS_JS
        );
    }

    #[test]
    fn reads_the_backup_as_base_when_the_game_file_was_replaced() {
        let (tmp, instance_dir, game_dir) = setup();
        let backup = tmp.path().join("backup").join(PLUGINS_JS);
        fs::create_dir_all(backup.parent().unwrap()).unwrap();
        fs::write(&backup, ORIGINAL).unwrap();
        fs::write(game_dir.join(PLUGINS_JS), "var $plugins = [];").unwrap();
        let alpha = install_mod(
            &instance_dir,
            "alpha",
            ModKind::Plugin,
            &[("www/js/plugins/Alpha.js", b"// alpha")],
        );

        let output = prepare(
            &instance_dir,
            &instance_dir,
            &game_dir,
            &game(),
            &[alpha],
            Some(&backup),
        )
        .unwrap();

        let content = String::from_utf8(output.files[0].content.clone()).unwrap();
        assert_eq!(names(&content), ["Original", "OtherTool", "Alpha"]);
    }

    #[test]
    fn rejects_an_unparseable_plugins_js() {
        let (_tmp, instance_dir, game_dir) = setup();
        fs::write(game_dir.join(PLUGINS_JS), "var $plugins = [not json];").unwrap();
        let alpha = install_mod(
            &instance_dir,
            "alpha",
            ModKind::Plugin,
            &[("www/js/plugins/Alpha.js", b"// alpha")],
        );

        let result = prepare(
            &instance_dir,
            &instance_dir,
            &game_dir,
            &game(),
            &[alpha],
            None,
        );

        assert!(matches!(result, Err(Error::InvalidOperation(_))));
    }

    #[test]
    fn saves_and_removes_state() {
        let (_tmp, instance_dir, _game_dir) = setup();
        let state = AdapterState {
            plugins_base: Some("base".to_string()),
        };

        save_state(&instance_dir, &state).unwrap();
        assert_eq!(load_state(&instance_dir).unwrap(), state);

        remove_state(&instance_dir).unwrap();
        assert_eq!(load_state(&instance_dir).unwrap(), AdapterState::default());
    }
}
