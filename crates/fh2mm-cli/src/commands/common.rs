use super::*;
use fh2mm_core::{config, instance};

/// Uses `--instance` if given, else the active instance, else the only one.
pub(crate) fn resolve_instance(data_root: &Path, requested: Option<&str>) -> Result<String> {
    if let Some(id) = requested {
        instance::load(data_root, id)?;
        return Ok(id.to_string());
    }

    let config = config::load(data_root)?;
    if let Some(id) = config.active_instance
        && instance::load(data_root, &id).is_ok()
    {
        return Ok(id);
    }

    let instances = instance::list(data_root)?;
    match instances.len() {
        0 => Err(CliError::Message(t("cli.error.no_instances"))),
        1 => Ok(instances[0].id.clone()),
        _ => Err(CliError::Message(t("cli.error.multiple_instances"))),
    }
}
