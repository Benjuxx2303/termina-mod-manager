//! Export and import of save sets as `.zip` files.

use super::*;

/// Suggested file name for exporting a set, e.g.
/// `fear-hunger-2-termina-predeterminado-mi-partida-20261204_1644.zip`.
///
/// Each name is lowercased and any run of characters Windows does not accept
/// in file names (which includes spaces) becomes a single hyphen. Empty parts
/// are skipped. The stamp is the local time.
pub fn export_file_name(instance_name: &str, profile_name: &str, save_set_name: &str) -> String {
    export_file_name_at(
        instance_name,
        profile_name,
        save_set_name,
        &now_for_export(),
    )
}

pub(super) fn export_file_name_at(
    instance: &str,
    profile: &str,
    save_set: &str,
    stamp: &str,
) -> String {
    let mut stem = String::new();
    for part in [instance, profile, save_set] {
        if let Some(part) = file_name_part(part) {
            if !stem.is_empty() {
                stem.push('-');
            }
            stem.push_str(&part);
        }
    }
    if !stem.is_empty() {
        stem.push('-');
    }
    stem.push_str(stamp);
    format!("{stem}.zip")
}

pub(super) fn file_name_part(name: &str) -> Option<String> {
    let mut part = String::new();
    let mut pending_hyphen = false;
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            if pending_hyphen && !part.is_empty() {
                part.push('-');
            }
            pending_hyphen = false;
            part.extend(ch.to_lowercase());
        } else {
            pending_hyphen = true;
        }
    }
    if part.is_empty() { None } else { Some(part) }
}

/// Writes `saveset.toml` and `saves/` to a `.zip`.
pub fn export(
    data_root: &Path,
    instance_id: &str,
    id: &str,
    output: &Path,
    overwrite: bool,
) -> Result<ExportReport> {
    let saveset = load(data_root, instance_id, id)?;
    let saves_root = set_saves(data_root, instance_id, id);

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

    let text = toml::to_string_pretty(&saveset).map_err(|source| Error::TomlSerialize {
        path: output.to_path_buf(),
        source,
    })?;

    let result = (|| -> Result<usize> {
        let file = File::create(&tmp).map_err(|source| Error::io(&tmp, source))?;
        let mut zip = ZipWriter::new(file);
        zip.start_file(EXPORT_META, zip_options())
            .map_err(|err| archive_error(output, err))?;
        zip.write_all(text.as_bytes())
            .map_err(|source| Error::io(&tmp, source))?;

        let mut files = 0;
        if saves_root.is_dir() {
            add_saves_to_zip(&mut zip, &saves_root, &saves_root, &mut files)?;
        }
        let file = zip.finish().map_err(|err| archive_error(output, err))?;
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

    tracing::info!(save_set = id, path = %output.display(), files, "save set exported");
    Ok(ExportReport {
        save_set: id.to_string(),
        path: output.to_path_buf(),
        files,
    })
}

/// Imports a save set previously written by [`export`] into a new set.
pub fn import(
    data_root: &Path,
    instance_id: &str,
    archive: &Path,
    id: Option<&str>,
    name: Option<&str>,
) -> Result<ImportReport> {
    paths::validate_id(instance_id)?;
    instance::load(data_root, instance_id)?;
    if !archive.is_file() {
        return Err(Error::io(
            archive,
            io::Error::new(io::ErrorKind::NotFound, "the file does not exist"),
        ));
    }

    let file = File::open(archive).map_err(|source| Error::io(archive, source))?;
    let mut zip = ZipArchive::new(file).map_err(|err| archive_error(archive, err))?;

    let mut source: Option<SaveSet> = None;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|err| archive_error(archive, err))?;
        if !entry.is_file()
            || !entry
                .name()
                .is_ok_and(|name| name.eq_ignore_ascii_case(EXPORT_META))
        {
            continue;
        }
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .map_err(|source| Error::io(archive, source))?;
        source = Some(
            toml::from_str(&text).map_err(|source| Error::TomlDeserialize {
                path: archive.to_path_buf(),
                source,
            })?,
        );
    }
    let source = source.ok_or_else(|| Error::MissingSaveSetInArchive {
        path: archive.to_path_buf(),
    })?;

    let target_id = match id {
        Some(id) => {
            paths::validate_id(id)?;
            if set_dir(data_root, instance_id, id).exists() {
                return Err(Error::AlreadyExists {
                    kind: KIND,
                    id: id.to_string(),
                });
            }
            id.to_string()
        }
        None => unique_set_id(
            data_root,
            instance_id,
            &paths::slugify(&source.name)
                .or_else(|| paths::slugify(&source.id))
                .unwrap_or_else(|| "imported".to_string()),
        ),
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

    let saveset = SaveSet {
        id: target_id.clone(),
        name,
        created_at: now_rfc3339(),
    };
    let target_dir = set_dir(data_root, instance_id, &target_id);
    let saves_root = paths::saveset_saves_dir(&target_dir);

    let result = (|| -> Result<usize> {
        paths::ensure_dir(&saves_root)?;
        saveset.write(&target_dir)?;

        let mut files = 0;
        for index in 0..zip.len() {
            let mut entry = zip
                .by_index(index)
                .map_err(|err| archive_error(archive, err))?;
            let entry_name = entry
                .name()
                .map_err(|err| archive_error(archive, err))?
                .replace('\\', "/");
            let Some(relative) = entry_name.strip_prefix(EXPORT_SAVES) else {
                continue;
            };
            if relative.is_empty() || entry_name.ends_with('/') {
                continue;
            }
            let destination = paths::safe_join(&saves_root, relative)?;
            if let Some(parent) = destination.parent() {
                paths::ensure_dir(parent)?;
            }
            let mut output =
                File::create(&destination).map_err(|source| Error::io(&destination, source))?;
            io::copy(&mut entry, &mut output).map_err(|source| Error::io(&destination, source))?;
            files += 1;
        }
        Ok(files)
    })();

    let files = match result {
        Ok(files) => files,
        Err(err) => {
            let _ = fs::remove_dir_all(&target_dir);
            return Err(err);
        }
    };

    tracing::info!(save_set = target_id, archive = %archive.display(), files, "save set imported");
    Ok(ImportReport {
        save_set: saveset,
        files,
    })
}

pub(super) fn zip_options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

pub(super) fn archive_error(path: &Path, message: impl std::fmt::Display) -> Error {
    Error::ProfileArchive {
        path: path.to_path_buf(),
        message: message.to_string(),
    }
}

pub(super) fn add_saves_to_zip<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    root: &Path,
    dir: &Path,
    files: &mut usize,
) -> Result<()> {
    let entries = fs::read_dir(dir).map_err(|source| Error::io(dir, source))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| Error::io(dir, source))?;
        paths.push(entry.path());
    }
    paths.sort();

    for path in paths {
        let file_type = fs::metadata(&path)
            .map_err(|source| Error::io(&path, source))?
            .file_type();
        if file_type.is_dir() {
            add_saves_to_zip(zip, root, &path, files)?;
        } else if file_type.is_file() {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| Error::InvalidRelativePath(path.display().to_string()))?;
            let name = format!(
                "{EXPORT_SAVES}{}",
                relative.to_string_lossy().replace('\\', "/")
            );
            zip.start_file(name, zip_options())
                .map_err(|err| archive_error(&path, err))?;
            let bytes = fs::read(&path).map_err(|source| Error::io(&path, source))?;
            zip.write_all(&bytes)
                .map_err(|source| Error::io(&path, source))?;
            *files += 1;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Junction and file helpers
// ---------------------------------------------------------------------------
