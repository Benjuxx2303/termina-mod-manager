//! `.fh2profile` export and import.

use super::*;

/// Format marker written at the top of every `.fh2profile` file.
pub const PROFILE_FILE_FORMAT: &str = "fh2profile";
/// Version of the `.fh2profile` format written by this build.
pub const PROFILE_FILE_VERSION: u32 = 1;

/// Contents of a `.fh2profile` file: mod metadata only, without mod files or
/// saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileFile {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub exported_at: String,
    #[serde(default)]
    pub mods: Vec<ProfileFileMod>,
}

/// One mod entry of a `.fh2profile` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileFileMod {
    pub id: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub version: String,
    /// Fingerprint of the installed mod files when it was exported.
    #[serde(default)]
    pub hash: String,
}

/// Result of exporting a profile to a `.fh2profile`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub profile: String,
    pub path: PathBuf,
    pub mods: usize,
}

/// Result of importing a `.fh2profile` or loading one into a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub profile: Profile,
    /// Mods listed in the file that are not installed in the instance.
    pub skipped_mods: Vec<String>,
}

/// Writes a profile's mod list (ids, order, enabled flags, versions and
/// hashes) to a `.fh2profile` file.
///
/// The output file is replaced only when `overwrite` is true. Mod files and
/// saves are not included.
pub fn export(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    output: &Path,
    overwrite: bool,
) -> Result<ExportReport> {
    let profile = load(data_root, instance_id, profile_id)?;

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

    let library_dir = mod_library_dir(data_root, instance_id)?;
    let mods: Vec<ProfileFileMod> = profile
        .mods
        .iter()
        .map(|entry| {
            let installed = modpack::load(&library_dir, &entry.id).ok();
            ProfileFileMod {
                id: entry.id.clone(),
                enabled: entry.enabled,
                version: installed
                    .as_ref()
                    .map(|item| item.version.clone())
                    .unwrap_or_default(),
                hash: installed.as_ref().map(mod_fingerprint).unwrap_or_default(),
            }
        })
        .collect();
    let file = ProfileFile {
        format: PROFILE_FILE_FORMAT.to_string(),
        version: PROFILE_FILE_VERSION,
        id: profile.id.clone(),
        name: profile.name.clone(),
        exported_at: clock::now_rfc3339(),
        mods,
    };

    let text = toml::to_string_pretty(&file).map_err(|source| Error::TomlSerialize {
        path: output.to_path_buf(),
        source,
    })?;
    paths::write_atomic(output, text.as_bytes())?;

    tracing::info!(
        profile = profile_id,
        path = %output.display(),
        mods = file.mods.len(),
        "profile exported"
    );
    Ok(ExportReport {
        profile: profile_id.to_string(),
        path: output.to_path_buf(),
        mods: file.mods.len(),
    })
}

/// Imports a profile previously written by [`export`].
///
/// Without an explicit `id`, one is derived from the file and made unique
/// inside the instance. Mods that are not installed in the instance are left
/// out of the imported profile and reported in [`ImportReport`].
pub fn import(
    data_root: &Path,
    instance_id: &str,
    archive: &Path,
    profile_id: Option<&str>,
    name: Option<&str>,
) -> Result<ImportReport> {
    paths::validate_id(instance_id)?;
    let instance = instance::load(data_root, instance_id)?;
    let source = read_profile_file(archive)?;

    let target_id = match profile_id {
        Some(id) => {
            paths::validate_id(id)?;
            if profile_dir(data_root, instance_id, id).exists() {
                return Err(Error::AlreadyExists {
                    kind: KIND,
                    id: id.to_string(),
                });
            }
            id.to_string()
        }
        None => unique_profile_id(data_root, instance_id, &source.id, &source.name),
    };

    let name = name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let imported = source.name.trim();
            (!imported.is_empty()).then(|| imported.to_string())
        })
        .unwrap_or_else(|| target_id.clone());

    let library_dir = paths::game_library_dir(data_root, &instance.game);
    let (mods, skipped_mods) = installed_mods(&library_dir, &source.mods);
    let profile = Profile {
        id: target_id.clone(),
        name,
        mods,
        save_set: None,
    };

    let target_dir = profile_dir(data_root, instance_id, &target_id);
    let result = (|| -> Result<()> {
        paths::ensure_dir(&target_dir)?;
        profile.write(&target_dir)
    })();

    if let Err(err) = result {
        let _ = fs::remove_dir_all(&target_dir);
        return Err(err);
    }

    tracing::info!(
        profile = target_id,
        archive = %archive.display(),
        skipped = skipped_mods.len(),
        "profile imported"
    );
    Ok(ImportReport {
        profile,
        skipped_mods,
    })
}

/// Loads a `.fh2profile` file into an existing profile, replacing its working
/// mod list. The profile id, name and save-set link are preserved.
pub fn load_file(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    archive: &Path,
) -> Result<ImportReport> {
    paths::validate_id(instance_id)?;
    paths::validate_id(profile_id)?;
    let mut profile = load(data_root, instance_id, profile_id)?;
    let source = read_profile_file(archive)?;

    let library_dir = mod_library_dir(data_root, instance_id)?;
    let (mods, skipped_mods) = installed_mods(&library_dir, &source.mods);
    profile.mods = mods;
    profile.write(&profile_dir(data_root, instance_id, profile_id))?;

    tracing::info!(
        profile = profile_id,
        archive = %archive.display(),
        skipped = skipped_mods.len(),
        "profile loaded from file"
    );
    Ok(ImportReport {
        profile,
        skipped_mods,
    })
}

fn read_profile_file(path: &Path) -> Result<ProfileFile> {
    let text = fs::read_to_string(path).map_err(|source| Error::io(path, source))?;
    let parsed: ProfileFile = toml::from_str(&text).map_err(|source| Error::ProfileArchive {
        path: path.to_path_buf(),
        message: source.to_string(),
    })?;
    if parsed.format != PROFILE_FILE_FORMAT {
        return Err(Error::InvalidProfileFormat {
            path: path.to_path_buf(),
        });
    }
    if parsed.version > PROFILE_FILE_VERSION {
        return Err(Error::UnsupportedProfileVersion {
            path: path.to_path_buf(),
            version: parsed.version,
        });
    }
    Ok(parsed)
}

fn installed_mods(library_dir: &Path, source: &[ProfileFileMod]) -> (Vec<ProfileMod>, Vec<String>) {
    let mut mods = Vec::new();
    let mut skipped = Vec::new();
    for entry in source {
        if modpack::load(library_dir, &entry.id).is_ok() {
            mods.push(ProfileMod {
                id: entry.id.clone(),
                enabled: entry.enabled,
            });
        } else {
            skipped.push(entry.id.clone());
        }
    }
    (mods, skipped)
}

/// Fingerprint of an installed mod: its file paths and per-file hashes.
fn mod_fingerprint(installed: &modpack::Mod) -> String {
    let mut hasher = blake3::Hasher::new();
    for file in &installed.files {
        hasher.update(file.path.as_bytes());
        hasher.update(b"\0");
        hasher.update(file.hash.as_bytes());
        hasher.update(b"\n");
    }
    hasher.finalize().to_hex().to_string()
}

/// Picks an id derived from the imported profile, adding a numeric suffix when
/// it is already taken.
fn unique_profile_id(
    data_root: &Path,
    instance_id: &str,
    source_id: &str,
    source_name: &str,
) -> String {
    let base = paths::slugify(source_id)
        .or_else(|| paths::slugify(source_name))
        .unwrap_or_else(|| "imported".to_string());
    let profiles = paths::profiles_dir(&paths::instance_dir(data_root, instance_id));
    paths::unique_name(&profiles, &base, "")
}
