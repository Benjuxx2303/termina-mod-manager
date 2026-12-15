//! Graphical interface for Termina Mod Manager, a mod manager for Fear & Hunger 2: Termina.
//!
//! All game and mod logic lives in `fh2mm-core`; this crate only draws the
//! window and forwards user actions to the core.

// No console window is created on Windows; `console` attaches or allocates one
// only when needed.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod console;

use std::path::PathBuf;

use eframe::egui;
use fh2mm_core::i18n::{self, Translator};
use fh2mm_core::{Error, config, logging, paths};

fn main() -> eframe::Result<()> {
    let data_root = match resolve_data_root() {
        Ok(root) => root,
        Err(error) => {
            let translator = Translator::load(None, &i18n::system_code());
            eprintln!("{}", translator.error_message(&error));
            std::process::exit(1);
        }
    };

    let config = config::load(&data_root).ok();
    let code = config
        .and_then(|config| config.language)
        .unwrap_or_else(|| i18n::default_for(&data_root));
    let translator = Translator::load(Some(&data_root), &code);
    let window_title = translator.t("app.window_title");

    if let Err(err) = logging::init(&data_root) {
        eprintln!(
            "{}",
            translator.tf("app.log_init_warning", &[("error", err.to_string())])
        );
    }
    tracing::info!(data_root = %data_root.display(), "GUI started");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 720.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        &window_title,
        options,
        Box::new(move |cc| {
            app::install_theme(&cc.egui_ctx);
            Ok(Box::new(app::App::new(data_root)))
        }),
    )
}

fn resolve_data_root() -> fh2mm_core::Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|err| Error::CurrentExe(err.to_string()))?;
    paths::data_root(&exe)
}
