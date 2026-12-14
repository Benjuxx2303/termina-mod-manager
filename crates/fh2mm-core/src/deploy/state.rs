//! `deployed.json`, `pending.json` and deployed-file verification.

use super::plan::*;
use super::*;
use crate::Warning;
use crate::error::OperationError;

pub(super) fn empty_manifest() -> Manifest {
    Manifest {
        version: MANIFEST_VERSION,
        profile: String::new(),
        deployed_at: String::new(),
        entries: Vec::new(),
    }
}

pub(super) fn load_manifest(instance_dir: &Path) -> Result<Option<Manifest>> {
    let file = paths::deployed_file(instance_dir);
    if !file.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&file).map_err(|error| Error::io(&file, error))?;
    let manifest = serde_json::from_slice(&bytes).map_err(|source| Error::JsonDeserialize {
        path: file.clone(),
        source,
    })?;
    Ok(Some(manifest))
}

pub(super) fn write_manifest(instance_dir: &Path, manifest: &Manifest) -> Result<()> {
    write_state_json(&paths::deployed_file(instance_dir), manifest)
}

pub(super) fn load_pending(instance_dir: &Path) -> Result<Pending> {
    let file = paths::pending_file(instance_dir);
    let bytes = fs::read(&file).map_err(|error| Error::io(&file, error))?;
    serde_json::from_slice(&bytes).map_err(|source| Error::JsonDeserialize {
        path: file.clone(),
        source,
    })
}

pub(super) fn write_pending(instance_dir: &Path, pending: &Pending) -> Result<()> {
    write_state_json(&paths::pending_file(instance_dir), pending)
}

pub(super) fn write_state_json<T>(file: &Path, value: &T) -> Result<()>
where
    T: Serialize + ?Sized,
{
    if let Some(parent) = file.parent() {
        paths::ensure_dir(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| Error::JsonSerialize {
        path: file.to_path_buf(),
        source,
    })?;
    paths::write_atomic(file, &bytes)
}

pub(super) fn pending_exists(instance_dir: &Path) -> bool {
    paths::pending_file(instance_dir).is_file()
}

pub(super) fn remove_state_file(file: &Path) -> Result<()> {
    match fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::io(file, error)),
    }
}

pub(super) fn build_pending_targets(
    desired: &DesiredState,
    plan: &Plan,
    previous: &Manifest,
) -> Vec<PendingTarget> {
    let writes: HashMap<String, &Write> = plan
        .writes
        .iter()
        .map(|write| (write.desired.path.to_lowercase(), write))
        .collect();
    let current: HashMap<String, &Entry> = previous
        .entries
        .iter()
        .map(|entry| (entry.path.to_lowercase(), entry))
        .collect();

    desired
        .files
        .iter()
        .map(|(key, file)| {
            let backup = match writes.get(key) {
                Some(write) => write.backup.clone(),
                None => current.get(key).and_then(|entry| entry.backup.clone()),
            };
            PendingTarget {
                path: file.path.clone(),
                mod_id: file.mod_id.clone(),
                hash: file.hash.clone(),
                backup,
            }
        })
        .collect()
}

pub(super) fn build_manifest_entries(
    desired: &DesiredState,
    plan: &Plan,
    previous: &Manifest,
    actual_methods: &HashMap<String, Placement>,
) -> Result<Vec<Entry>> {
    let writes: HashMap<String, &Write> = plan
        .writes
        .iter()
        .map(|write| (write.desired.path.to_lowercase(), write))
        .collect();
    let current: HashMap<String, &Entry> = previous
        .entries
        .iter()
        .map(|entry| (entry.path.to_lowercase(), entry))
        .collect();

    let mut entries = Vec::with_capacity(desired.files.len());
    for (key, file) in &desired.files {
        let entry = match writes.get(key) {
            Some(write) => Entry {
                path: file.path.clone(),
                mod_id: file.mod_id.clone(),
                method: actual_methods.get(key).copied().ok_or_else(|| {
                    Error::InvalidOperation(OperationError::DeploymentMethodMissing {
                        path: file.path.clone(),
                    })
                })?,
                hash: file.hash.clone(),
                backup: write.backup.clone(),
            },
            None => current
                .get(key)
                .map(|entry| (*entry).clone())
                .ok_or_else(|| {
                    Error::InvalidOperation(OperationError::PreviousStateMissing {
                        path: file.path.clone(),
                    })
                })?,
        };
        entries.push(entry);
    }
    entries.sort_by_key(|entry| entry.path.to_lowercase());
    Ok(entries)
}

pub(super) fn verify_entries(instance: &Instance, entries: &[Entry]) -> Result<Vec<Warning>> {
    let mut warnings = Vec::new();
    for entry in entries {
        let dest = paths::safe_join(&instance.game_dir, &entry.path)?;
        match hash_file(&dest)? {
            None => warnings.push(Warning::DeployedFileMissing {
                path: entry.path.clone(),
            }),
            Some(hash) if hash != entry.hash => warnings.push(Warning::DeployedFileChanged {
                path: entry.path.clone(),
            }),
            Some(_) => {}
        }
    }
    Ok(warnings)
}

#[derive(Debug)]
pub(super) struct KnownPath {
    pub(super) path: String,
    pub(super) hashes: BTreeSet<String>,
    pub(super) backup: Option<String>,
}

pub(super) fn collect_known_paths(pending: &Pending) -> BTreeMap<String, KnownPath> {
    let mut known: BTreeMap<String, KnownPath> = BTreeMap::new();
    for entry in &pending.previous {
        let info = known
            .entry(entry.path.to_lowercase())
            .or_insert_with(|| KnownPath {
                path: entry.path.clone(),
                hashes: BTreeSet::new(),
                backup: None,
            });
        info.hashes.insert(entry.hash.clone());
        if info.backup.is_none() {
            info.backup = entry.backup.clone();
        }
    }
    for target in &pending.target {
        let info = known
            .entry(target.path.to_lowercase())
            .or_insert_with(|| KnownPath {
                path: target.path.clone(),
                hashes: BTreeSet::new(),
                backup: None,
            });
        info.hashes.insert(target.hash.clone());
        if info.backup.is_none() {
            info.backup = target.backup.clone();
        }
    }
    known
}
