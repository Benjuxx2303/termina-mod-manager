//! Root detection and file collection for imported mods.

use super::*;
use crate::error::OperationError;

pub(super) fn detect_root(extracted: &Path, game: &GameDefinition) -> RootLayout {
    let content_root = game.content_root.trim();
    if !content_root.is_empty()
        && let Some(base) = find_base_with_child_dir(extracted, content_root)
    {
        return RootLayout {
            base,
            needs_content_root: false,
        };
    }
    if let Some(base) = find_base_with_game_dir(extracted, &game.mod_roots) {
        return RootLayout {
            base,
            needs_content_root: !content_root.is_empty(),
        };
    }

    // A lone wrapper folder (for example `MyMod/Plugin.js`) is dropped too,
    // ignoring readmes and junk files that may sit next to it.
    let entries: Vec<PathBuf> = read_dir_sorted(extracted)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| !is_ignored_root_entry(name, path.is_dir()))
        })
        .collect();
    if entries.len() == 1 && entries[0].is_dir() {
        return RootLayout {
            base: entries[0].clone(),
            needs_content_root: false,
        };
    }
    RootLayout {
        base: extracted.to_path_buf(),
        needs_content_root: false,
    }
}

pub(super) fn find_base_with_child_dir(root: &Path, child: &str) -> Option<PathBuf> {
    let mut queue = VecDeque::from([(root.to_path_buf(), 0_usize)]);
    while let Some((dir, depth)) = queue.pop_front() {
        if has_dir_child(&dir, child) {
            return Some(dir);
        }
        if depth < MAX_ROOT_DEPTH {
            for sub in child_dirs(&dir) {
                queue.push_back((sub, depth + 1));
            }
        }
    }
    None
}

pub(super) fn find_base_with_game_dir(root: &Path, mod_roots: &[String]) -> Option<PathBuf> {
    let mut queue = VecDeque::from([(root.to_path_buf(), 0_usize)]);
    while let Some((dir, depth)) = queue.pop_front() {
        if mod_roots.iter().any(|name| has_dir_child(&dir, name)) {
            return Some(dir);
        }
        if depth < MAX_ROOT_DEPTH {
            for sub in child_dirs(&dir) {
                queue.push_back((sub, depth + 1));
            }
        }
    }
    None
}

pub(super) fn has_dir_child(dir: &Path, name: &str) -> bool {
    read_dir_sorted(dir)
        .into_iter()
        .any(|path| path.is_dir() && name_matches(&path, name))
}

pub(super) fn name_matches(path: &Path, expected: &str) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.eq_ignore_ascii_case(expected))
}

pub(super) fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    read_dir_sorted(dir)
        .into_iter()
        .filter(|path| path.is_dir())
        .collect()
}

pub(super) fn read_dir_sorted(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    paths.sort_by_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    paths
}

// ---------------------------------------------------------------------------
// Collecting files
// ---------------------------------------------------------------------------

/// Walks the mod root, moving non-game files to `extra/` and returning the
/// remaining files relative to `base`.
pub(super) fn collect_files(base: &Path, extra: &Path) -> Result<(Vec<PathBuf>, Vec<String>)> {
    let mut files = Vec::new();
    let mut ignored = Vec::new();

    for path in read_dir_sorted(base) {
        let Some(name) = path.file_name() else {
            continue;
        };
        let is_dir = path.is_dir();

        if is_ignored_root_entry(name, is_dir) {
            ignored.push(move_to_dir(&path, extra)?);
        } else if is_dir {
            collect_nested(&path, Path::new(name), &mut files)?;
        } else if path.is_file() {
            files.push(PathBuf::from(name));
        }
    }

    files.sort_by_key(|path| slash_string(path).to_lowercase());
    ignored.sort_by_key(|name| name.to_lowercase());
    Ok((files, ignored))
}

/// Moves ignored files found outside the mod root (for example next to a
/// wrapper folder) into `extra/`.
pub(super) fn collect_ignored_root(
    dir: &Path,
    extra: &Path,
    ignored: &mut Vec<String>,
) -> Result<()> {
    for path in read_dir_sorted(dir) {
        let Some(name) = path.file_name() else {
            continue;
        };
        if is_ignored_root_entry(name, path.is_dir()) {
            ignored.push(move_to_dir(&path, extra)?);
        }
    }
    Ok(())
}

/// Moves `source` into `dir`, choosing a free name if it already exists, and
/// returns the name used.
pub(super) fn move_to_dir(source: &Path, dir: &Path) -> Result<String> {
    paths::ensure_dir(dir)?;
    let file_name = source
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| Error::InvalidPath(source.to_path_buf()))?;

    let mut destination = dir.join(file_name);
    if destination.exists() {
        let stem = source
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or("archivo");
        let extension = source.extension().and_then(OsStr::to_str);
        let mut counter = 2;
        loop {
            let name = match extension {
                Some(extension) => format!("{stem}-{counter}.{extension}"),
                None => format!("{stem}-{counter}"),
            };
            destination = dir.join(name);
            if !destination.exists() {
                break;
            }
            counter += 1;
            if counter > 1_000 {
                return Err(Error::InvalidOperation(OperationError::IgnoredFileNotSaved));
            }
        }
    }

    fs::rename(source, &destination).map_err(|error| Error::io(&destination, error))?;
    destination
        .file_name()
        .and_then(OsStr::to_str)
        .map(str::to_string)
        .ok_or(Error::InvalidPath(destination))
}

pub(super) fn collect_nested(dir: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for path in read_dir_sorted(dir) {
        let Some(name) = path.file_name() else {
            continue;
        };
        let child = relative.join(name);
        if path.is_dir() {
            collect_nested(&path, &child, files)?;
        } else if path.is_file() {
            files.push(child);
        }
    }
    Ok(())
}

pub(super) fn is_ignored_root_entry(name: &OsStr, is_dir: bool) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    if is_dir {
        return IGNORED_ROOT_DIRS.contains(&name.as_str());
    }
    if matches!(name.as_str(), ".ds_store" | "thumbs.db" | "desktop.ini") {
        return true;
    }
    if IGNORED_ROOT_NAMES
        .iter()
        .any(|prefix| name.starts_with(prefix))
    {
        return true;
    }
    Path::new(&name)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| IGNORED_ROOT_EXTENSIONS.contains(&extension))
}

// ---------------------------------------------------------------------------
// Copying and hashing
// ---------------------------------------------------------------------------

pub(super) fn copy_and_hash(source: &Path, target: &Path) -> Result<String> {
    let input = File::open(source).map_err(|error| Error::io(source, error))?;
    let mut input = BufReader::new(input);
    let output = File::create(target).map_err(|error| Error::io(target, error))?;
    let mut output = BufWriter::new(output);

    let mut hasher = Hasher::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = input
            .read(&mut buffer)
            .map_err(|error| Error::io(source, error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        output
            .write_all(&buffer[..read])
            .map_err(|error| Error::io(target, error))?;
    }
    output.flush().map_err(|error| Error::io(target, error))?;

    Ok(hasher.finalize().to_hex().to_string())
}
