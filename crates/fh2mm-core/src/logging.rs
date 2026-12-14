//! File logging shared by the CLI and the GUI.
//!
//! Events are appended to `<data_root>/logs/fh2mm.log`. Neither binary prints
//! to the console by default; the log file is the diagnostic trail.

use std::fs::OpenOptions;

use tracing_subscriber::EnvFilter;

use crate::error::{Error, Result};
use crate::paths;

/// Default filter used when `RUST_LOG` is not set.
const DEFAULT_FILTER: &str = "fh2mm=debug,info";

/// Starts writing events to the application log file.
///
/// Safe to call once per process; a second call is ignored.
pub fn init(data_root: &std::path::Path) -> Result<()> {
    let dir = paths::app_logs_dir(data_root);
    paths::ensure_dir(&dir)?;
    let file = paths::app_log_file(data_root);

    let handle = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .map_err(|source| Error::io(&file, source))?;

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(std::sync::Mutex::new(handle))
        .finish();

    // Another initialisation in the same process is not an error.
    let _ = tracing::subscriber::set_global_default(subscriber);
    Ok(())
}
