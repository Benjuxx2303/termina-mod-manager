//! Installed mods: metadata in `mod.toml` plus their files.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::{EntityKind, Error, Result};
use crate::{instance, paths, profile, toml_io};

const KIND: EntityKind = EntityKind::Mod;

/// What kind of mod this is, as far as the importer could tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModKind {
    #[default]
    Unknown,
    Plugin,
    Overhaul,
}

/// One file inside `files/`, identified by its path relative to `game_dir`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModFile {
    /// Relative path using `/` separators, e.g. `www/js/plugins/BetterSaves.js`.
    pub path: String,
    /// BLAKE3 hash of the file contents, in lowercase hexadecimal.
    pub hash: String,
}

/// Contents of `mods/<id>/mod.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mod {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_archive: Option<String>,
    #[serde(default)]
    pub imported_at: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub kind: ModKind,
    /// Archive entries that were left out of `files/` during import.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_files: Vec<String>,
    /// Files inside `files/` with their hashes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<ModFile>,
}

impl Mod {
    /// Writes `mod.toml` inside the mod's directory, creating it if needed.
    pub fn write(&self, library_dir: &Path) -> Result<()> {
        self.write_to(&paths::mod_dir(library_dir, &self.id))
    }

    /// Writes `mod.toml` directly into `mod_dir`, creating it if needed.
    pub fn write_to(&self, mod_dir: &Path) -> Result<()> {
        paths::ensure_dir(mod_dir)?;
        toml_io::write(&paths::mod_toml(mod_dir), self)
    }
}

/// Loads an installed mod by id from a game library.
pub fn load(library_dir: &Path, id: &str) -> Result<Mod> {
    paths::validate_id(id)?;
    let file = paths::mod_toml(&paths::mod_dir(library_dir, id));
    if !file.is_file() {
        return Err(Error::NotFound {
            kind: KIND,
            id: id.to_string(),
        });
    }
    read_mod(&file)
}

/// Reads `mod.toml` and checks that every recorded path is safe to join to a
/// game folder on every platform.
fn read_mod(file: &Path) -> Result<Mod> {
    let installed: Mod = toml_io::read(file)?;
    for entry in &installed.files {
        paths::validate_relative(&entry.path)?;
    }
    Ok(installed)
}

/// Lists the mods of a game library, sorted by id.
pub fn list(library_dir: &Path) -> Result<Vec<Mod>> {
    let dir = paths::mods_dir(library_dir);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut mods: Vec<Mod> = Vec::new();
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
        let file = paths::mod_toml(&path);
        if file.is_file() {
            mods.push(read_mod(&file)?);
        }
    }
    mods.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(mods)
}

/// Outcome of uninstalling a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteReport {
    pub id: String,
    /// Number of profiles (in every instance of the game) it was removed from.
    pub profiles: usize,
}

/// Outcome of exporting a mod as a `.zip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub id: String,
    pub path: PathBuf,
    pub files: usize,
}

/// Absolute path of the folder holding a mod's metadata and files.
pub fn folder(library_dir: &Path, id: &str) -> Result<PathBuf> {
    load(library_dir, id)?;
    Ok(paths::mod_dir(library_dir, id))
}

/// Shared library of the game used by an instance.
fn library_of(data_root: &Path, instance_id: &str) -> Result<PathBuf> {
    let instance = instance::load(data_root, instance_id)?;
    Ok(paths::game_library_dir(data_root, &instance.game))
}

/// Opens the mod's folder in the system file manager.
pub fn open_folder(data_root: &Path, instance_id: &str, id: &str) -> Result<PathBuf> {
    paths::validate_id(instance_id)?;
    let library = library_of(data_root, instance_id)?;
    let dir = folder(&library, id)?;
    open::that(&dir).map_err(|err| Error::Open {
        path: dir.clone(),
        message: err.to_string(),
    })?;
    Ok(dir)
}

/// Deletes a mod from the game library and removes it from every profile of
/// every instance that uses that game.
///
/// Files already deployed into a game folder are left alone; the next deploy
/// (or restoring the original game) withdraws them.
pub fn delete(data_root: &Path, instance_id: &str, id: &str) -> Result<DeleteReport> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    let target = instance::load(data_root, instance_id)?;
    let library = paths::game_library_dir(data_root, &target.game);
    load(&library, id)?;

    let mut profiles = 0;
    for instance in instance::list(data_root)? {
        if !instance.game.eq_ignore_ascii_case(&target.game) {
            continue;
        }
        let instance_dir = paths::instance_dir(data_root, &instance.id);
        for mut profile in profile::list(data_root, &instance.id)? {
            let before = profile.mods.len();
            profile.mods.retain(|entry| entry.id != id);
            if profile.mods.len() != before {
                profile.write(&paths::profile_dir(&instance_dir, &profile.id))?;
                profiles += 1;
            }
        }
    }

    let dir = paths::mod_dir(&library, id);
    fs::remove_dir_all(&dir).map_err(|source| Error::io(&dir, source))?;
    tracing::info!(
        instance = instance_id,
        game = target.game,
        mod_id = id,
        profiles,
        "mod deleted"
    );
    Ok(DeleteReport {
        id: id.to_string(),
        profiles,
    })
}

/// Writes the mod's files to a `.zip`, keeping their paths relative to the
/// game folder so the archive can be imported again.
pub fn export_zip(
    data_root: &Path,
    instance_id: &str,
    id: &str,
    output: &Path,
    overwrite: bool,
) -> Result<ExportReport> {
    paths::validate_id(instance_id)?;
    paths::validate_id(id)?;
    let library = library_of(data_root, instance_id)?;
    let installed = load(&library, id)?;

    if output.exists() && !overwrite {
        return Err(Error::AlreadyExists {
            kind: EntityKind::File,
            id: output.display().to_string(),
        });
    }
    let parent = match output.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    paths::ensure_dir(parent)?;
    let file_name = output
        .file_name()
        .ok_or_else(|| Error::InvalidPath(output.to_path_buf()))?;
    let tmp = parent.join(format!(".{}.tmp", file_name.to_string_lossy()));
    let files_root = paths::mod_files_dir(&paths::mod_dir(&library, id));

    let result = (|| -> Result<usize> {
        let file = File::create(&tmp).map_err(|source| Error::io(&tmp, source))?;
        let mut zip = ZipWriter::new(file);
        let mut files = 0;
        for entry in &installed.files {
            let source = files_root.join(&entry.path);
            let bytes = fs::read(&source).map_err(|source_err| Error::io(&source, source_err))?;
            zip.start_file(entry.path.clone(), zip_options())
                .map_err(|err| zip_write_error(output, err))?;
            zip.write_all(&bytes)
                .map_err(|source| Error::io(&tmp, source))?;
            files += 1;
        }
        let file = zip.finish().map_err(|err| zip_write_error(output, err))?;
        file.sync_all().map_err(|source| Error::io(&tmp, source))?;

        if overwrite && output.exists() {
            fs::remove_file(output).map_err(|source| Error::io(output, source))?;
        }
        fs::rename(&tmp, output).map_err(|source| Error::io(output, source))?;
        Ok(files)
    })();

    let files = match result {
        Ok(files) => files,
        Err(err) => {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
    };

    tracing::info!(
        instance = instance_id,
        mod_id = id,
        path = %output.display(),
        files,
        "mod exported"
    );
    Ok(ExportReport {
        id: id.to_string(),
        path: output.to_path_buf(),
        files,
    })
}

fn zip_options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn zip_write_error(path: &Path, message: impl std::fmt::Display) -> Error {
    Error::ZipWrite {
        path: path.to_path_buf(),
        message: message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn setup() -> (TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().to_path_buf();
        (tmp, path)
    }

    fn sample(id: &str, kind: ModKind) -> Mod {
        Mod {
            id: id.to_string(),
            name: format!("Mod {id}"),
            version: "1.0.0".to_string(),
            source_archive: Some(format!("downloads/{id}.zip")),
            imported_at: "2026-12-02T20:00:00-03:00".to_string(),
            notes: String::new(),
            kind,
            ignored_files: Vec::new(),
            files: Vec::new(),
        }
    }

    #[test]
    fn parses_design_example() {
        let text = r#"
id = "better-saves"
name = "Better Saves"
version = "1.9.1"
source_archive = "downloads/BetterSaves.zip"
imported_at = "2026-12-02T20:00:00-03:00"
notes = ""
kind = "plugin"
"#;

        let installed: Mod = toml::from_str(text).unwrap();

        assert_eq!(installed.id, "better-saves");
        assert_eq!(installed.kind, ModKind::Plugin);
        assert_eq!(
            installed.source_archive.as_deref(),
            Some("downloads/BetterSaves.zip")
        );
    }

    #[test]
    fn applies_defaults_for_optional_fields() {
        let text = r#"
id = "minimal"
name = "Minimal"
"#;

        let installed: Mod = toml::from_str(text).unwrap();

        assert_eq!(installed.version, "");
        assert_eq!(installed.source_archive, None);
        assert_eq!(installed.imported_at, "");
        assert_eq!(installed.notes, "");
        assert_eq!(installed.kind, ModKind::Unknown);
    }

    #[test]
    fn writes_loads_and_lists_mods() {
        let (_tmp, instance_dir) = setup();
        let overhaul = sample("overhaul", ModKind::Overhaul);
        let plugin = sample("plugin", ModKind::Plugin);
        overhaul.write(&instance_dir).unwrap();
        plugin.write(&instance_dir).unwrap();

        assert_eq!(load(&instance_dir, "plugin").unwrap(), plugin);
        assert_eq!(list(&instance_dir).unwrap(), vec![overhaul, plugin.clone()]);
        assert!(paths::mod_toml(&paths::mod_dir(&instance_dir, "plugin")).is_file());
    }

    #[test]
    fn writes_source_archive_with_forward_slashes_as_given() {
        let (_tmp, instance_dir) = setup();
        let installed = sample("slash", ModKind::Unknown);

        installed.write(&instance_dir).unwrap();

        let text =
            fs::read_to_string(paths::mod_toml(&paths::mod_dir(&instance_dir, "slash"))).unwrap();
        assert!(text.contains("source_archive = \"downloads/slash.zip\""));
    }

    #[test]
    fn loading_unknown_mod_fails() {
        let (_tmp, instance_dir) = setup();

        let result = load(&instance_dir, "missing");

        assert!(matches!(result, Err(Error::NotFound { .. })));
    }

    #[test]
    fn empty_mods_dir_lists_nothing() {
        let (_tmp, instance_dir) = setup();

        assert!(list(&instance_dir).unwrap().is_empty());
    }

    #[test]
    fn rejects_mod_files_with_unsafe_paths() {
        for bad in ["www/a:stream", "../escape", "www/CON.txt", "www/.. /evil"] {
            let (_tmp, library_dir) = setup();
            let mut installed = sample("evil", ModKind::Plugin);
            installed.files.push(ModFile {
                path: bad.to_string(),
                hash: "0".repeat(64),
            });
            installed.write(&library_dir).unwrap();

            let result = load(&library_dir, "evil");

            assert!(
                matches!(result, Err(Error::InvalidRelativePath(_))),
                "{bad} should be rejected, got {result:?}"
            );
            assert!(matches!(
                list(&library_dir),
                Err(Error::InvalidRelativePath(_))
            ));
        }
    }

    fn setup_instance() -> (TempDir, std::path::PathBuf, String) {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        let game_dir = tmp.path().join("Game");
        fs::create_dir_all(&data_root).unwrap();
        fs::create_dir_all(&game_dir).unwrap();
        let created = instance::create(&data_root, "Termina", &game_dir).unwrap();
        (tmp, data_root, created.id)
    }

    fn library_dir(data_root: &Path, instance_id: &str) -> PathBuf {
        let instance = instance::load(data_root, instance_id).unwrap();
        paths::game_library_dir(data_root, &instance.game)
    }

    #[test]
    fn deletes_mod_and_removes_it_from_profiles() {
        let (_tmp, data_root, instance_id) = setup_instance();
        let instance_dir = library_dir(&data_root, &instance_id);
        sample("example", ModKind::Plugin)
            .write(&instance_dir)
            .unwrap();
        profile::add_mod(
            &data_root,
            &instance_id,
            instance::DEFAULT_PROFILE_ID,
            "example",
        )
        .unwrap();

        let report = delete(&data_root, &instance_id, "example").unwrap();

        assert_eq!(report.id, "example");
        assert_eq!(report.profiles, 1);
        assert!(!paths::mod_dir(&instance_dir, "example").exists());
        let profile =
            profile::load(&data_root, &instance_id, instance::DEFAULT_PROFILE_ID).unwrap();
        assert!(profile.mods.is_empty());
        assert!(matches!(
            load(&instance_dir, "example"),
            Err(Error::NotFound { .. })
        ));
    }

    #[test]
    fn deleting_unknown_mod_fails() {
        let (_tmp, data_root, instance_id) = setup_instance();

        let result = delete(&data_root, &instance_id, "missing");

        assert!(matches!(result, Err(Error::NotFound { .. })));
    }

    #[test]
    fn deletes_a_shared_mod_from_every_instance_of_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        let data_root = tmp.path().join("data");
        fs::create_dir_all(&data_root).unwrap();
        let first_dir = tmp.path().join("game-first");
        let second_dir = tmp.path().join("game-second");
        fs::create_dir_all(&first_dir).unwrap();
        fs::create_dir_all(&second_dir).unwrap();
        let first = instance::create(&data_root, "First", &first_dir).unwrap();
        let second = instance::create(&data_root, "Second", &second_dir).unwrap();

        let library = library_dir(&data_root, &first.id);
        sample("shared", ModKind::Plugin).write(&library).unwrap();
        for instance in [&first, &second] {
            profile::add_mod(
                &data_root,
                &instance.id,
                instance::DEFAULT_PROFILE_ID,
                "shared",
            )
            .unwrap();
        }

        let report = delete(&data_root, &first.id, "shared").unwrap();

        assert_eq!(report.profiles, 2);
        assert!(!paths::mod_dir(&library, "shared").exists());
        for instance in [&first, &second] {
            let profile =
                profile::load(&data_root, &instance.id, instance::DEFAULT_PROFILE_ID).unwrap();
            assert!(profile.mods.is_empty());
        }
    }

    #[test]
    fn exports_mod_files_relative_to_the_game_folder() {
        let (_tmp, data_root, instance_id) = setup_instance();
        let instance_dir = library_dir(&data_root, &instance_id);
        let files_root = paths::mod_files_dir(&paths::mod_dir(&instance_dir, "plugin"));
        paths::ensure_dir(&files_root.join("www/js/plugins")).unwrap();
        fs::write(files_root.join("www/js/plugins/Foo.js"), b"// foo").unwrap();
        let installed = Mod {
            id: "plugin".to_string(),
            name: "Plugin".to_string(),
            version: String::new(),
            source_archive: None,
            imported_at: String::new(),
            notes: String::new(),
            kind: ModKind::Plugin,
            ignored_files: Vec::new(),
            files: vec![ModFile {
                path: "www/js/plugins/Foo.js".to_string(),
                hash: "hash".to_string(),
            }],
        };
        installed.write(&instance_dir).unwrap();
        let output = data_root.join("out/plugin.zip");

        let report = export_zip(&data_root, &instance_id, "plugin", &output, true).unwrap();

        assert_eq!(report.id, "plugin");
        assert_eq!(report.files, 1);
        assert_eq!(report.path, output);
        let file = File::open(&output).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert_eq!(archive.len(), 1);
        assert!(archive.by_name("www/js/plugins/Foo.js").is_ok());
    }

    #[test]
    fn export_refuses_to_overwrite_unless_asked() {
        let (_tmp, data_root, instance_id) = setup_instance();
        let instance_dir = library_dir(&data_root, &instance_id);
        sample("plugin", ModKind::Plugin)
            .write(&instance_dir)
            .unwrap();
        let output = data_root.join("plugin.zip");
        fs::write(&output, b"old").unwrap();

        let result = export_zip(&data_root, &instance_id, "plugin", &output, false);

        assert!(matches!(result, Err(Error::AlreadyExists { .. })));
        assert!(export_zip(&data_root, &instance_id, "plugin", &output, true).is_ok());
    }
}
