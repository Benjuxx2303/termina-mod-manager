//! Importing mods from `.zip`, `.7z` and `.rar` archives.
//!
//! The importer follows the design document: the original archive is kept in
//! `downloads/`, its contents are extracted to `tmp/` with zip-slip protection,
//! the mod root is detected heuristically, non-game files are moved aside and
//! the remaining files are copied to `mods/<id>/files/` with BLAKE3 hashes.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};

use blake3::Hasher;
use sevenz_rust2::{ArchiveEntry, ArchiveReader, Password};
use zip::ZipArchive;

use crate::clock::now_rfc3339;
use crate::error::{EntityKind, Error, OperationError, Result};
use crate::game::GameDefinition;
use crate::instance;
use crate::modpack::{Mod, ModFile, ModKind};
use crate::paths;

const MAX_ROOT_DEPTH: usize = 2;

/// File extensions at the root of a mod that are never part of the game.
const IGNORED_ROOT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "png", "jpg", "jpeg", "gif", "bmp", "webp", "url", "lnk", "nfo",
];

/// Root directory or files that are clearly not game content.
const IGNORED_ROOT_NAMES: &[&str] = &[
    "readme",
    "license",
    "licence",
    "changelog",
    "credits",
    "install",
];

/// Junk directories created by operating systems or editors.
const IGNORED_ROOT_DIRS: &[&str] = &[
    "__macosx",
    ".git",
    ".svn",
    ".idea",
    ".vscode",
    "$recycle.bin",
];

/// Options that override the importer heuristics.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Mod id; derived from the archive file name when absent.
    pub id: Option<String>,
    /// Display name; derived from the archive file name when absent.
    pub name: Option<String>,
    /// Prefix for every file inside `files/`. `Some("")` disables the automatic
    /// `www/` prefix.
    pub prefix: Option<String>,
}

/// Result of a successful import.
#[derive(Debug, Clone)]
pub struct ImportReport {
    pub installed: Mod,
    /// Top-level directory shared by all imported files, if any (usually `www`).
    pub root: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArchiveFormat {
    Zip,
    SevenZ,
    Rar,
}

impl ArchiveFormat {
    fn from_path(path: &Path) -> Result<Self> {
        let extension = path
            .extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase);
        match extension.as_deref() {
            Some("zip") => Ok(Self::Zip),
            Some("7z") => Ok(Self::SevenZ),
            Some("rar") => Ok(Self::Rar),
            _ => Err(Error::UnsupportedArchive(path.display().to_string())),
        }
    }
}

struct RootLayout {
    /// Directory whose contents map to `files/`.
    base: PathBuf,
    /// Whether the game's content root has to be prepended to every path.
    needs_content_root: bool,
}

/// Imports an archive into the mod library of the instance's game.
pub fn import(
    data_root: &Path,
    instance_id: &str,
    archive: &Path,
    options: &ImportOptions,
) -> Result<ImportReport> {
    paths::validate_id(instance_id)?;
    let instance = instance::load(data_root, instance_id)?;
    let game = crate::game::load(data_root, &instance.game)?;
    let library_dir = paths::game_library_dir(data_root, &instance.game);

    if !archive.is_file() {
        return Err(Error::io(
            archive,
            io::Error::new(io::ErrorKind::NotFound, "no existe el archivo"),
        ));
    }
    let format = ArchiveFormat::from_path(archive)?;
    let (id, name) = choose_identity(archive, options, &library_dir)?;
    let manual_prefix = options.prefix.as_deref().map(parse_prefix).transpose()?;

    paths::ensure_dir(&paths::downloads_dir(&library_dir))?;
    let download_name = copy_to_downloads(archive, &paths::downloads_dir(&library_dir))?;
    let source_archive = format!("downloads/{download_name}");

    let work = unique_tmp_dir(&library_dir, &id)?;
    let result = import_into(
        &work,
        &library_dir,
        archive,
        format,
        &id,
        &name,
        &source_archive,
        manual_prefix,
        &game,
    );
    // The work directory always goes away; on failure nothing from it is kept.
    let _ = fs::remove_dir_all(&work);

    let installed = result?;
    let root = common_root(&installed.files);
    tracing::info!(
        instance = instance_id,
        game = instance.game,
        mod_id = installed.id,
        files = installed.files.len(),
        "mod imported"
    );
    Ok(ImportReport { installed, root })
}

#[allow(clippy::too_many_arguments)]
fn import_into(
    work: &Path,
    library_dir: &Path,
    archive: &Path,
    format: ArchiveFormat,
    id: &str,
    name: &str,
    source_archive: &str,
    manual_prefix: Option<String>,
    game: &GameDefinition,
) -> Result<Mod> {
    let extracted = work.join("extracted");
    paths::ensure_dir(&extracted)?;
    match format {
        ArchiveFormat::Zip => extract_zip(archive, &extracted)?,
        ArchiveFormat::SevenZ => extract_7z(archive, &extracted)?,
        ArchiveFormat::Rar => extract_rar(archive, &extracted)?,
    }

    let layout = detect_root(&extracted, game);
    let content_root = game.content_root.replace('\\', "/");
    let content_root = content_root.trim_matches('/');
    let prefix = match manual_prefix {
        Some(prefix) => prefix,
        None if layout.needs_content_root => content_root.to_string(),
        None => String::new(),
    };

    let staging = work.join("out");
    let files_dir = paths::mod_files_dir(&staging);
    let extra_dir = paths::mod_extra_dir(&staging);
    paths::ensure_dir(&files_dir)?;

    let mut ignored_files = Vec::new();
    if layout.base != extracted {
        // Readmes or screenshots next to the wrapper folder also belong in `extra/`.
        collect_ignored_root(&extracted, &extra_dir, &mut ignored_files)?;
    }
    let (relative_files, base_ignored) = collect_files(&layout.base, &extra_dir)?;
    ignored_files.extend(base_ignored);
    ignored_files.sort_by_key(|name| name.to_lowercase());

    if relative_files.is_empty() {
        return Err(Error::InvalidOperation(OperationError::NoGameFiles));
    }

    let mut seen = std::collections::HashSet::new();
    let mut mod_files = Vec::with_capacity(relative_files.len());
    for relative in &relative_files {
        let target_relative = with_prefix(&prefix, relative);
        let key = slash_string(&target_relative).to_lowercase();
        if !seen.insert(key) {
            return Err(Error::InvalidOperation(OperationError::DuplicatePaths {
                path: slash_string(&target_relative),
            }));
        }

        let target = files_dir.join(&target_relative);
        if let Some(parent) = target.parent() {
            paths::ensure_dir(parent)?;
        }
        let hash = copy_and_hash(&layout.base.join(relative), &target)?;
        mod_files.push(ModFile {
            path: slash_string(&target_relative),
            hash,
        });
    }
    mod_files.sort_by_key(|file| file.path.to_lowercase());

    let kind = classify(&mod_files);
    let installed = Mod {
        id: id.to_string(),
        name: name.to_string(),
        version: String::new(),
        source_archive: Some(source_archive.to_string()),
        imported_at: now_rfc3339(),
        notes: String::new(),
        kind,
        ignored_files,
        files: mod_files,
    };
    installed.write_to(&staging)?;

    let final_dir = paths::mod_dir(library_dir, id);
    paths::ensure_dir(&paths::mods_dir(library_dir))?;
    fs::rename(&staging, &final_dir).map_err(|source| Error::io(&final_dir, source))?;
    Ok(installed)
}

fn choose_identity(
    archive: &Path,
    options: &ImportOptions,
    library_dir: &Path,
) -> Result<(String, String)> {
    let stem = archive
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .trim();

    let id = match &options.id {
        Some(id) => paths::validate_id(id)?.to_string(),
        None => paths::slugify(stem).ok_or_else(|| Error::InvalidName(stem.to_string()))?,
    };
    if paths::mod_dir(library_dir, &id).exists() {
        return Err(Error::AlreadyExists {
            kind: EntityKind::Mod,
            id,
        });
    }

    let name = options
        .name
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(stem);
    let name = if name.is_empty() {
        id.clone()
    } else {
        name.to_string()
    };
    Ok((id, name))
}

/// Copies the archive to `downloads/`, picking a free name if needed, and
/// returns the chosen file name.
fn copy_to_downloads(archive: &Path, downloads: &Path) -> Result<String> {
    let file_name = archive
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| Error::InvalidPath(archive.to_path_buf()))?;

    if archive
        .parent()
        .is_some_and(|parent| paths::paths_equal(parent, downloads))
    {
        return Ok(file_name.to_string());
    }

    let stem = archive.file_stem().and_then(OsStr::to_str).unwrap_or("mod");
    let extension = archive.extension().and_then(OsStr::to_str);

    let mut candidate = downloads.join(file_name);
    let mut counter = 2;
    while candidate.exists() {
        let name = match extension {
            Some(extension) => format!("{stem}-{counter}.{extension}"),
            None => format!("{stem}-{counter}"),
        };
        candidate = downloads.join(name);
        counter += 1;
        if counter > 1_000 {
            return Err(Error::InvalidOperation(OperationError::NoFreeDownloadName));
        }
    }

    fs::copy(archive, &candidate).map_err(|source| Error::io(&candidate, source))?;
    candidate
        .file_name()
        .and_then(OsStr::to_str)
        .map(str::to_string)
        .ok_or(Error::InvalidPath(candidate))
}

fn unique_tmp_dir(library_dir: &Path, id: &str) -> Result<PathBuf> {
    let tmp = paths::tmp_dir(library_dir);
    paths::ensure_dir(&tmp)?;
    for counter in 0..1_000 {
        let name = if counter == 0 {
            format!("import-{id}")
        } else {
            format!("import-{id}-{counter}")
        };
        let candidate = tmp.join(name);
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => return Err(Error::io(&candidate, source)),
        }
    }
    Err(Error::InvalidOperation(OperationError::NoTempImportDir))
}

fn parse_prefix(raw: &str) -> Result<String> {
    let normalized = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().to_string()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(Error::InvalidRelativePath(raw.to_string()));
            }
        }
    }
    Ok(parts.join("/"))
}

fn with_prefix(prefix: &str, relative: &Path) -> PathBuf {
    if prefix.is_empty() {
        relative.to_path_buf()
    } else {
        PathBuf::from(prefix).join(relative)
    }
}

fn slash_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn common_root(files: &[ModFile]) -> String {
    let mut first = None;
    for file in files {
        let mut parts = file.path.split('/');
        let Some(top) = parts.next() else {
            return String::new();
        };
        if parts.next().is_none() {
            // A top-level file does not define a common directory.
            return String::new();
        }
        match &first {
            None => first = Some(top.to_string()),
            Some(existing) if existing != top => return String::new(),
            Some(_) => {}
        }
    }
    first.unwrap_or_default()
}

fn classify(files: &[ModFile]) -> ModKind {
    if files.is_empty() {
        return ModKind::Unknown;
    }
    if files
        .iter()
        .all(|file| file.path.to_lowercase().ends_with(".js"))
    {
        return ModKind::Plugin;
    }
    ModKind::Overhaul
}

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

mod extract;
mod layout;

use extract::{extract_7z, extract_rar, extract_zip};

/// Extracts a ZIP archive validating every entry path (zip-slip and symlinks).
pub(crate) fn extract_zip_safe(archive_path: &Path, dest: &Path) -> Result<()> {
    extract_zip(archive_path, dest)
}

/// Builds a ZIP read error for a bad entry.
pub(crate) fn zip_entry_error(path: &Path, error: impl std::fmt::Display) -> Error {
    extract::zip_error(path, crate::error::ArchiveContext::ReadEntry, error)
}
use layout::{collect_files, collect_ignored_root, copy_and_hash, detect_root};

#[cfg(test)]
mod tests;
