//! Structured warnings produced by core operations.
//!
//! Warnings never stop an operation; the CLI and the GUI translate them with
//! the catalog keys returned by [`Warning::i18n_key`].

/// A non-fatal problem found while importing, deploying or repairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    AdapterOddPluginName { name: String },
    BackupAlreadyExists { backup: String },
    OriginalBackupMissing { path: String },
    SaveFolderSkipped { target: String },
    DeployedFileMissing { path: String },
    DeployedFileChanged { path: String },
    UnknownDeployment { path: String },
    NotARegularFile { path: String },
    PendingDeployment,
}

impl Warning {
    /// Catalog key for this warning.
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::AdapterOddPluginName { .. } => "warning.adapter_odd_name",
            Self::BackupAlreadyExists { .. } => "warning.backup_already_exists",
            Self::OriginalBackupMissing { .. } => "warning.original_backup_missing",
            Self::SaveFolderSkipped { .. } => "warning.save_folder_skipped",
            Self::DeployedFileMissing { .. } => "warning.deployed_file_missing",
            Self::DeployedFileChanged { .. } => "warning.deployed_file_changed",
            Self::UnknownDeployment { .. } => "warning.unknown_deployment",
            Self::NotARegularFile { .. } => "warning.not_a_file",
            Self::PendingDeployment => "warning.pending_deployment",
        }
    }

    /// Values for the placeholders of [`Warning::i18n_key`].
    pub fn i18n_args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::AdapterOddPluginName { name } => vec![("name", name.clone())],
            Self::BackupAlreadyExists { backup } => vec![("backup", backup.clone())],
            Self::OriginalBackupMissing { path } => vec![("path", path.clone())],
            Self::SaveFolderSkipped { target } => vec![("target", target.clone())],
            Self::DeployedFileMissing { path }
            | Self::DeployedFileChanged { path }
            | Self::UnknownDeployment { path }
            | Self::NotARegularFile { path } => vec![("path", path.clone())],
            Self::PendingDeployment => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    #[test]
    fn warning_keys_exist_in_both_languages() {
        let warnings = [
            Warning::AdapterOddPluginName {
                name: String::new(),
            },
            Warning::BackupAlreadyExists {
                backup: String::new(),
            },
            Warning::OriginalBackupMissing {
                path: String::new(),
            },
            Warning::SaveFolderSkipped {
                target: String::new(),
            },
            Warning::DeployedFileMissing {
                path: String::new(),
            },
            Warning::DeployedFileChanged {
                path: String::new(),
            },
            Warning::UnknownDeployment {
                path: String::new(),
            },
            Warning::NotARegularFile {
                path: String::new(),
            },
            Warning::PendingDeployment,
        ];
        for warning in warnings {
            for code in ["es", "en"] {
                let translator = Translator::load(None, code);
                let key = warning.i18n_key();
                assert_ne!(translator.t(key), key, "missing key {key} in {code}");
                let _ = warning.i18n_args();
            }
        }
    }
}
