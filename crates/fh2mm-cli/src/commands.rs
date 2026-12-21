//! Command dispatch and shared imports.

use std::path::Path;

use fh2mm_core::launch::{self, LaunchMethod};
use fh2mm_core::{logging, migrate};

use crate::cli::{
    Cli, Command, DataCommand, InstanceCommand, LangCommand, ModCommand, ProfileCommand,
    SavesetCommand,
};
use crate::error::{CliError, Result};
use crate::output::{
    ask, cancelled, files_label, kind_label, placement_label, print_conflicts, print_warnings,
    switch_mode_label, t, tf, tr,
};

mod common;
mod data;
mod deploy;
mod instance;
mod lang;
mod mods;
mod profile;
mod saveset;
mod update;

use common::resolve_instance;
use data::run_data;
use deploy::{run_conflicts, run_deploy, run_launch, run_repair, run_restore, run_status};
use instance::run_instance;
use lang::run_lang;
use mods::run_mod;
use profile::run_profile;
use saveset::run_saveset;
use update::run_update;

pub(crate) fn run(cli: Cli, data_root: &Path) -> Result<()> {
    if let Err(err) = logging::init(data_root) {
        eprintln!(
            "{}",
            tf(
                "cli.warning.prefix",
                &[(
                    "error",
                    tf("cli.error.log_init", &[("error", err.to_string())])
                )]
            )
        );
    }
    tracing::info!(command = ?cli.command, "fh2mm started");

    if let Some(report) = migrate::run_if_needed(data_root)? {
        println!(
            "{}",
            tf(
                "migration.done",
                &[
                    ("instances", report.instances.len().to_string()),
                    ("sets", report.save_sets.len().to_string()),
                    ("mods", report.mods.to_string()),
                ]
            )
        );
        for backup in &report.backups {
            println!(
                "{}",
                tf(
                    "migration.backup",
                    &[("path", backup.display().to_string())]
                )
            );
        }
    }

    match cli.command {
        Command::Instance { command } => run_instance(data_root, command),
        Command::Profile { command } => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_profile(data_root, &instance_id, command)
        }
        Command::Saveset { command } => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_saveset(data_root, &instance_id, command)
        }
        Command::Mod { command } => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_mod(data_root, &instance_id, command)
        }
        Command::Deploy { dry_run } => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_deploy(data_root, &instance_id, dry_run)
        }
        Command::Restore { yes } => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_restore(data_root, &instance_id, yes)
        }
        Command::Repair => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_repair(data_root, &instance_id)
        }
        Command::Launch { exe, .. } => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            let method = if exe {
                LaunchMethod::Exe
            } else {
                LaunchMethod::Steam
            };
            run_launch(data_root, &instance_id, method)
        }
        Command::Conflicts => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_conflicts(data_root, &instance_id)
        }
        Command::Status => {
            let instance_id = resolve_instance(data_root, cli.instance.as_deref())?;
            run_status(data_root, &instance_id)
        }
        Command::Lang { command } => run_lang(data_root, command),
        Command::Data { command } => run_data(data_root, command),
        Command::Update { check, channel } => {
            let channel = match channel.as_deref() {
                Some("nightly") => Some(fh2mm_core::update::Channel::Nightly),
                Some(_) => Some(fh2mm_core::update::Channel::Stable),
                None => None,
            };
            run_update(data_root, check, channel)
        }
    }
}
