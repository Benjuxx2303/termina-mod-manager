//! Archive extraction (`.zip`, `.7z` and `.rar`).

use unrar::{Archive, VolumeInfo};

use super::*;
use crate::error::ArchiveContext;

pub(super) fn extract_zip(archive_path: &Path, dest: &Path) -> Result<()> {
    let file = File::open(archive_path).map_err(|source| Error::io(archive_path, source))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|error| zip_error(archive_path, ArchiveContext::InvalidZip, error))?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| zip_error(archive_path, ArchiveContext::ReadEntry, error))?;
        let raw = entry
            .name()
            .map_err(|error| zip_error(archive_path, ArchiveContext::InvalidEntryName, error))?
            .into_owned();
        let normalized = raw.replace('\\', "/");
        let trimmed = normalized.trim_end_matches('/');

        if trimmed.is_empty() {
            continue;
        }
        let target =
            paths::safe_join(dest, trimmed).map_err(|_| Error::UnsafeEntry(raw.clone()))?;

        if entry.is_dir() || normalized.ends_with('/') {
            paths::ensure_dir(&target)?;
            continue;
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170_000 == 0o120_000)
        {
            return Err(Error::UnsafeEntry(raw));
        }

        if let Some(parent) = target.parent() {
            paths::ensure_dir(parent)?;
        }
        let mut output = File::create(&target).map_err(|source| Error::io(&target, source))?;
        io::copy(&mut entry, &mut output).map_err(|source| Error::io(&target, source))?;
    }
    Ok(())
}

pub(super) fn extract_7z(archive_path: &Path, dest: &Path) -> Result<()> {
    let mut reader = ArchiveReader::open(archive_path, Password::empty())
        .map_err(|error| sevenz_error(archive_path, ArchiveContext::InvalidSevenZ, error))?;

    let mut failure: Option<Error> = None;
    let result = reader.for_each_entries(|entry, contents| {
        if failure.is_some() {
            return Ok(false);
        }
        match extract_7z_entry(dest, entry, contents) {
            Ok(()) => Ok(true),
            Err(error) => {
                failure = Some(error);
                Err(io::Error::other("entry rejected").into())
            }
        }
    });

    if let Some(error) = failure {
        return Err(error);
    }
    result.map_err(|error| sevenz_error(archive_path, ArchiveContext::ExtractSevenZ, error))?;
    Ok(())
}

pub(super) fn extract_7z_entry(
    dest: &Path,
    entry: &ArchiveEntry,
    contents: &mut dyn Read,
) -> Result<()> {
    let raw = entry.name.clone();
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');

    if entry.is_anti_item || !entry.has_stream {
        return Ok(());
    }
    if trimmed.is_empty() {
        return Err(Error::UnsafeEntry(raw));
    }
    let target = paths::safe_join(dest, trimmed).map_err(|_| Error::UnsafeEntry(raw.clone()))?;

    if entry.is_directory {
        paths::ensure_dir(&target)?;
        return Ok(());
    }
    // Reparse points include symlinks and junctions; never extract them.
    if entry.has_windows_attributes && entry.windows_attributes & 0x400 != 0 {
        return Err(Error::UnsafeEntry(raw));
    }

    if let Some(parent) = target.parent() {
        paths::ensure_dir(parent)?;
    }
    let mut output = File::create(&target).map_err(|source| Error::io(&target, source))?;
    io::copy(contents, &mut output).map_err(|source| Error::io(&target, source))?;
    Ok(())
}

pub(super) fn extract_rar(archive_path: &Path, dest: &Path) -> Result<()> {
    // libunrar resolves relative destinations against the process working
    // directory, so the extraction root must be absolute.
    let dest = std::path::absolute(dest).map_err(|source| Error::io(dest, source))?;
    paths::ensure_dir(&dest)?;

    let mut archive = Archive::new(archive_path)
        .open_for_processing()
        .map_err(|error| rar_error(archive_path, ArchiveContext::InvalidRar, &error))?;
    if archive.volume_info() != VolumeInfo::None {
        return Err(Error::InvalidOperation(OperationError::MultiVolumeRar));
    }

    loop {
        let Some(entry) = archive
            .read_header()
            .map_err(|error| rar_error(archive_path, ArchiveContext::InvalidRar, &error))?
        else {
            break;
        };

        let header = entry.entry();
        let raw = normalized_entry_name(&header.filename);
        let trimmed = raw.trim_end_matches('/');

        if header.is_directory() {
            if !trimmed.is_empty() {
                let target = checked_target(&dest, trimmed)?;
                paths::ensure_dir(&target)?;
            }
            archive = entry
                .skip()
                .map_err(|error| rar_error(archive_path, ArchiveContext::ExtractRar, &error))?;
            continue;
        }
        if header.is_encrypted() {
            return Err(Error::Rar {
                path: archive_path.to_path_buf(),
                context: ArchiveContext::EncryptedRar,
                message: raw,
            });
        }
        if entry_is_link(header.file_attr) {
            return Err(Error::UnsafeEntry(raw));
        }

        let target = checked_target(&dest, trimmed)?;
        if let Some(parent) = target.parent() {
            paths::ensure_dir(parent)?;
        }
        archive = entry
            .extract_to(&target)
            .map_err(|error| rar_error(archive_path, ArchiveContext::ExtractRar, &error))?;

        // Defense in depth in case libunrar created a link despite the header.
        #[cfg(unix)]
        if fs::symlink_metadata(&target).is_ok_and(|meta| meta.file_type().is_symlink()) {
            let _ = fs::remove_file(&target);
            return Err(Error::UnsafeEntry(raw));
        }
    }
    Ok(())
}

pub(super) fn normalized_entry_name(filename: &Path) -> String {
    filename.to_string_lossy().replace('\\', "/")
}

/// Joins a validated entry name to the extraction root, rejecting empty names,
/// NUL characters and every form of path traversal. Backslashes are treated as
/// separators on every platform so an archive written on Windows cannot smuggle
/// `..` past the check on Linux.
pub(super) fn checked_target(dest: &Path, relative: &str) -> Result<PathBuf> {
    let normalized = relative.replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(Error::UnsafeEntry(relative.to_string()));
    }
    paths::safe_join(dest, trimmed).map_err(|_| Error::UnsafeEntry(relative.to_string()))
}

/// Whether the entry attributes describe a link instead of a regular file.
///
/// Unix modes carry the file type in the `0o170000` mask; Windows attributes
/// have no such type bits, so a setgid regular file is not mistaken for a
/// reparse point.
pub(super) fn entry_is_link(file_attr: u32) -> bool {
    match file_attr & 0o170_000 {
        0o120_000 => true,
        0 => file_attr & 0x400 != 0,
        _ => false,
    }
}

pub(super) fn rar_error(
    path: &Path,
    context: ArchiveContext,
    error: impl std::fmt::Display,
) -> Error {
    Error::Rar {
        path: path.to_path_buf(),
        context,
        message: error.to_string(),
    }
}

pub(super) fn zip_error(
    path: &Path,
    context: ArchiveContext,
    error: impl std::fmt::Display,
) -> Error {
    Error::Zip {
        path: path.to_path_buf(),
        context,
        message: error.to_string(),
    }
}

pub(super) fn sevenz_error(
    path: &Path,
    context: ArchiveContext,
    error: impl std::fmt::Display,
) -> Error {
    Error::SevenZ {
        path: path.to_path_buf(),
        context,
        message: error.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Root detection
// ---------------------------------------------------------------------------
