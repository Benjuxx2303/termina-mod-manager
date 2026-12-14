//! Small helpers to read and write TOML files atomically.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::paths;

pub(crate) fn write<T>(path: &Path, value: &T) -> Result<()>
where
    T: Serialize + ?Sized,
{
    let text = toml::to_string_pretty(value).map_err(|source| Error::TomlSerialize {
        path: path.to_path_buf(),
        source,
    })?;
    paths::write_atomic(path, text.as_bytes())
}

pub(crate) fn read<T>(path: &Path) -> Result<T>
where
    T: DeserializeOwned,
{
    let text = std::fs::read_to_string(path).map_err(|source| Error::io(path, source))?;
    toml::from_str(&text).map_err(|source| Error::TomlDeserialize {
        path: path.to_path_buf(),
        source,
    })
}
