use super::dialogs::ensure_extension;
use super::*;

// Mod operations triggered from the interface.

impl App {
    /// Visible name of a mod in the library, falling back to its id.
    pub(in crate::app) fn mod_display_name(&self, id: &str) -> String {
        self.rows
            .iter()
            .find(|row| row.id == id)
            .map(|row| row.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub(in crate::app) fn export_mod(&mut self, id: &str, path: PathBuf) {
        let Some(instance_id) = self.instance_id.clone() else {
            return;
        };
        let path = ensure_extension(path, "zip");
        match modpack::export_zip(&self.data_root, &instance_id, id, &path, true) {
            Ok(report) => {
                let message = self.tf(
                    "mod.exported",
                    &[
                        ("id", report.id),
                        ("path", report.path.display().to_string()),
                        ("files", report.files.to_string()),
                    ],
                );
                self.log(Level::Ok, message);
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.fail(message);
            }
        }
    }
}
