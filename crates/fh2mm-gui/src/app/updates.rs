use super::*;

// Update checks against GitHub Releases.

impl App {
    pub(in crate::app) fn start_update_check(&mut self, manual: bool) {
        if self.update_check.is_some() {
            return;
        }
        self.update_check_manual = manual;
        let (tx, rx) = mpsc::channel();
        self.update_check = Some(rx);
        let channel = self.update_channel;
        std::thread::spawn(move || {
            let _ = tx.send(update::check(channel));
        });
    }

    pub(in crate::app) fn poll_update_check(&mut self, ctx: &egui::Context) {
        let result = match self.update_check.as_ref() {
            Some(rx) => match rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(BUSY_REPAINT);
                    return;
                }
                Err(TryRecvError::Disconnected) => Err(Error::UpdateResponse {
                    message: "update check ended without a result".to_string(),
                }),
            },
            None => return,
        };
        self.update_check = None;
        let manual = std::mem::take(&mut self.update_check_manual);
        match result {
            Ok(UpdateCheck::UpToDate { current }) => {
                self.update_available = None;
                let message = self.tf("update.up_to_date", &[("version", current.to_string())]);
                self.update_note = Some(message.clone());
                self.log(Level::Info, message);
            }
            Ok(UpdateCheck::Available {
                latest,
                release_url,
                ..
            }) => {
                let message = self.tf("update.available.short", &[("version", latest.to_string())]);
                self.update_available = Some(UpdateAvailable {
                    version: latest.to_string(),
                    release_url,
                });
                self.update_note = Some(message.clone());
                self.log(Level::Ok, message);
            }
            Ok(UpdateCheck::NoRelease { channel }) => {
                self.update_available = None;
                let label = self.t(channel.i18n_key());
                let message = self.tf("update.no_release", &[("channel", label)]);
                self.update_note = Some(message.clone());
                self.log(Level::Info, message);
            }
            Err(err) => {
                let message = self.error_text(&err);
                self.update_note = Some(message.clone());
                if manual {
                    self.fail(message);
                } else {
                    self.log(Level::Warn, message);
                }
            }
        }
    }
}
