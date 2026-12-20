//! Small filesystem helpers shared by the deploy and save set code.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{Error, OperationError, Result};
use crate::instance::Instance;
use crate::paths;

/// Fails unless the game folder of `instance` exists.
pub(crate) fn ensure_game_dir(instance: &Instance) -> Result<()> {
    if instance.game_dir.is_dir() {
        Ok(())
    } else {
        Err(Error::InvalidGameDir(instance.game_dir.clone()))
    }
}

/// Moves a file, replacing an existing destination file atomically when both
/// paths share a volume and rejecting a directory in its place.
pub(crate) fn move_file(source: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        paths::ensure_dir(parent)?;
    }
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.is_dir() => {
            return Err(Error::InvalidOperation(
                OperationError::DirectoryWhereFileExpected {
                    path: target.display().to_string(),
                },
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(Error::io(target, error)),
    }

    match replace_rename(source, target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_file_atomic(source, target)?;
            fs::remove_file(source).map_err(|error| Error::io(source, error))
        }
        Err(error) => Err(Error::io(target, error)),
    }
}

/// Copies `source` over `target` by writing a hidden sibling temporary file,
/// flushing it to disk and renaming it into place, so `target` always holds
/// either the previous file or the complete new one.
pub(crate) fn copy_file_atomic(source: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        paths::ensure_dir(parent)?;
    }
    let tmp = unique_sibling(target, "tmp");
    let result = (|| -> Result<()> {
        let mut input = fs::File::open(source).map_err(|error| Error::io(source, error))?;
        let mut output = fs::File::create(&tmp).map_err(|error| Error::io(&tmp, error))?;
        io::copy(&mut input, &mut output).map_err(|error| Error::io(&tmp, error))?;
        output.sync_all().map_err(|error| Error::io(&tmp, error))?;
        drop(output);
        replace_rename(&tmp, target).map_err(|error| Error::io(target, error))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Replaces directory `target` with the contents built by `build`.
///
/// The copy is prepared in a hidden sibling directory and swapped in with two
/// renames; the previous directory is deleted afterwards. If the process dies
/// between the renames, [`recover_dir`] puts the previous directory back.
pub(crate) fn replace_dir<F>(target: &Path, build: F) -> Result<()>
where
    F: FnOnce(&Path) -> Result<()>,
{
    let parent = target
        .parent()
        .ok_or_else(|| Error::InvalidPath(target.to_path_buf()))?;
    paths::ensure_dir(parent)?;
    let staging = unique_sibling(target, "new");
    let previous = unique_sibling(target, "old");
    if let Err(error) = build(&staging) {
        let _ = remove_path(&staging);
        return Err(error);
    }
    let had_target = match fs::symlink_metadata(target) {
        Ok(_) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => {
            let _ = remove_path(&staging);
            return Err(Error::io(target, error));
        }
    };
    if had_target && let Err(error) = fs::rename(target, &previous) {
        let _ = remove_path(&staging);
        return Err(Error::io(target, error));
    }
    if let Err(error) = fs::rename(&staging, target) {
        if had_target {
            let _ = fs::rename(&previous, target);
        }
        let _ = remove_path(&staging);
        return Err(Error::io(target, error));
    }
    if had_target {
        remove_path(&previous).map_err(|error| Error::io(&previous, error))?;
    }
    Ok(())
}

/// Repairs the leftovers of an interrupted [`replace_dir`] on `target`.
///
/// If a previous directory was moved aside and `target` is missing, it is put
/// back; staging directories and old copies left behind are deleted.
pub(crate) fn recover_dir(target: &Path) -> Result<()> {
    let Some(parent) = target.parent() else {
        return Ok(());
    };
    let Some(name) = target.file_name().and_then(|name| name.to_str()) else {
        return Ok(());
    };
    let old_prefix = format!(".{name}.old-");
    let new_prefix = format!(".{name}.new-");
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(Error::io(parent, error)),
    };
    let mut old_dirs = Vec::new();
    let mut staging_dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| Error::io(parent, error))?;
        let file_name = entry.file_name();
        let Some(text) = file_name.to_str() else {
            continue;
        };
        if text.starts_with(&old_prefix) {
            old_dirs.push(entry.path());
        } else if text.starts_with(&new_prefix) {
            staging_dirs.push(entry.path());
        }
    }
    if !target.exists() && !old_dirs.is_empty() {
        let previous = old_dirs.remove(0);
        fs::rename(&previous, target).map_err(|error| Error::io(target, error))?;
    }
    for path in old_dirs.iter().chain(staging_dirs.iter()) {
        remove_path(path).map_err(|error| Error::io(path, error))?;
    }
    Ok(())
}

/// Hidden sibling name used for temporary files and directory swaps.
fn unique_sibling(path: &Path, tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("tmp");
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".{name}.{tag}-{}-{count}", std::process::id()))
}

/// Removes a file or a directory, treating a missing path as success. Links
/// are removed as links, never followed.
fn remove_path(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Renames `source` over `target`, replacing an existing target file.
#[cfg(unix)]
fn replace_rename(source: &Path, target: &Path) -> io::Result<()> {
    fs::rename(source, target)
}

#[cfg(windows)]
fn replace_rename(source: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: both pointers reference NUL-terminated UTF-16 buffers that are
    // alive for the duration of the call and only read by MoveFileExW.
    let ok = unsafe { MoveFileExW(source.as_ptr(), target.as_ptr(), MOVEFILE_REPLACE_EXISTING) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(any(unix, windows)))]
fn replace_rename(source: &Path, target: &Path) -> io::Result<()> {
    match fs::remove_file(target) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fs::rename(source, target)
}

/// Reports whether `path` exists and has no entries.
pub(crate) fn dir_is_empty(path: &Path) -> Result<bool> {
    let mut entries = fs::read_dir(path).map_err(|error| Error::io(path, error))?;
    Ok(entries.next().is_none())
}

/// Number of hard links that point at `path`; `1` for an ordinary file.
#[cfg(unix)]
pub(crate) fn hardlink_count(path: &Path) -> Result<u64> {
    use std::os::unix::fs::MetadataExt;

    fs::metadata(path)
        .map(|metadata| metadata.nlink())
        .map_err(|error| Error::io(path, error))
}

/// Number of hard links that point at `path`; `1` for an ordinary file.
#[cfg(windows)]
pub(crate) fn hardlink_count(path: &Path) -> Result<u64> {
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };

    let file = File::open(path).map_err(|error| Error::io(path, error))?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: `file` owns a live handle for the duration of the call and
    // `info` is a writable, correctly sized BY_HANDLE_FILE_INFORMATION.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    if ok == 0 {
        return Err(Error::io(path, io::Error::last_os_error()));
    }
    Ok(u64::from(info.nNumberOfLinks))
}

/// Number of hard links that point at `path`; `1` for an ordinary file.
#[cfg(not(any(unix, windows)))]
pub(crate) fn hardlink_count(_path: &Path) -> Result<u64> {
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_is_empty_distinguishes_files_from_empty_folders() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(dir_is_empty(tmp.path()).unwrap());
        fs::write(tmp.path().join("file"), b"data").unwrap();
        assert!(!dir_is_empty(tmp.path()).unwrap());
    }

    #[test]
    fn move_file_replaces_an_existing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let target = tmp.path().join("target");
        fs::write(&source, b"new").unwrap();
        fs::write(&target, b"old").unwrap();

        move_file(&source, &target).unwrap();

        assert!(!source.exists());
        assert_eq!(fs::read(&target).unwrap(), b"new");
    }

    #[test]
    fn move_file_rejects_a_folder_in_the_target() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let target = tmp.path().join("target");
        fs::write(&source, b"new").unwrap();
        fs::create_dir(&target).unwrap();

        assert!(matches!(
            move_file(&source, &target),
            Err(Error::InvalidOperation(_))
        ));
    }

    #[test]
    fn hardlink_count_counts_links() {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        fs::write(&first, b"data").unwrap();

        assert_eq!(hardlink_count(&first).unwrap(), 1);

        fs::hard_link(&first, &second).unwrap();

        assert_eq!(hardlink_count(&first).unwrap(), 2);
        assert_eq!(hardlink_count(&second).unwrap(), 2);
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn copy_file_atomic_replaces_and_leaves_no_temporary_files() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let target = tmp.path().join("target");
        fs::write(&source, b"new contents").unwrap();
        fs::write(&target, b"old").unwrap();

        copy_file_atomic(&source, &target).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new contents");
        assert_eq!(names(tmp.path()), ["source", "target"]);
    }

    #[test]
    fn replace_dir_swaps_the_whole_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("saves");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("old.rpgsave"), b"old").unwrap();

        replace_dir(&target, |staging| {
            fs::create_dir_all(staging).unwrap();
            fs::write(staging.join("new.rpgsave"), b"new").unwrap();
            Ok(())
        })
        .unwrap();

        assert_eq!(names(&target), ["new.rpgsave"]);
        assert_eq!(names(tmp.path()), ["saves"]);
    }

    #[test]
    fn replace_dir_keeps_the_target_when_building_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("saves");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("keep.rpgsave"), b"keep").unwrap();

        let result = replace_dir(&target, |staging| {
            fs::create_dir_all(staging).unwrap();
            fs::write(staging.join("partial.rpgsave"), b"partial").unwrap();
            Err(Error::InvalidPath(staging.to_path_buf()))
        });

        assert!(result.is_err());
        assert_eq!(names(&target), ["keep.rpgsave"]);
        assert_eq!(names(tmp.path()), ["saves"]);
    }

    #[test]
    fn recover_dir_puts_back_the_previous_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("saves");
        let old = tmp.path().join(".saves.old-123-0");
        let staging = tmp.path().join(".saves.new-123-1");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("file.rpgsave"), b"previous").unwrap();
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("stale.rpgsave"), b"stale").unwrap();

        recover_dir(&target).unwrap();

        assert_eq!(names(&target), ["file.rpgsave"]);
        assert_eq!(fs::read(target.join("file.rpgsave")).unwrap(), b"previous");
        assert_eq!(names(tmp.path()), ["saves"]);
    }

    #[test]
    fn recover_dir_cleans_leftovers_when_the_target_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("saves");
        let old = tmp.path().join(".saves.old-123-0");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("current.rpgsave"), b"current").unwrap();
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("stale.rpgsave"), b"stale").unwrap();

        recover_dir(&target).unwrap();

        assert_eq!(names(&target), ["current.rpgsave"]);
        assert_eq!(names(tmp.path()), ["saves"]);
    }
}
