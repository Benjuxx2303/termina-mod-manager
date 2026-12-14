//! Small filesystem helpers shared by the deploy and save set code.

use std::fs;
use std::io;
use std::path::Path;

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

/// Moves a file, replacing an existing destination file and rejecting a
/// directory in its place.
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
        Ok(_) => fs::remove_file(target).map_err(|error| Error::io(target, error))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(Error::io(target, error)),
    }

    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(source, target).map_err(|error| Error::io(source, error))?;
            fs::remove_file(source).map_err(|error| Error::io(source, error))
        }
    }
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
}
