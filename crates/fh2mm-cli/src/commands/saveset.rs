use super::*;
use fh2mm_core::instance::ProfileSwitchSaves;
use fh2mm_core::{instance, saveset};

pub(crate) fn run_saveset(
    data_root: &Path,
    instance_id: &str,
    command: SavesetCommand,
) -> Result<()> {
    let instance = instance::load(data_root, instance_id)?;
    match command {
        SavesetCommand::List => {
            let sets = saveset::list(data_root, instance_id)?;
            if sets.is_empty() {
                println!("{}", t("saveset.empty"));
                return Ok(());
            }
            for set in sets {
                let marker = if instance.active_save_set.as_deref() == Some(set.id.as_str()) {
                    "*"
                } else {
                    " "
                };
                println!(
                    "{}",
                    tf(
                        "saveset.list_line",
                        &[
                            ("marker", marker.to_string()),
                            ("id", set.id),
                            ("name", set.name)
                        ]
                    )
                );
            }
            match &instance.active_save_set {
                Some(active) => println!("{}", tf("saveset.active", &[("id", active.clone())])),
                None => println!("{}", t("saveset.not_adopted")),
            }
            Ok(())
        }
        SavesetCommand::Create { id, name } => {
            let name = name.unwrap_or_else(|| id.clone());
            let created = saveset::create(data_root, instance_id, &id, &name)?;
            println!(
                "{}",
                tf(
                    "saveset.created",
                    &[("id", created.id), ("name", created.name)]
                )
            );
            Ok(())
        }
        SavesetCommand::Clone {
            source,
            target,
            name,
        } => {
            let fallback_name = if name.is_none() {
                let source_set = saveset::load(data_root, instance_id, &source)?;
                Some(tf(
                    "saveset.clone_default_name",
                    &[("name", source_set.name)],
                ))
            } else {
                None
            };
            let name = name.or(fallback_name).unwrap_or_else(|| target.clone());
            let cloned = saveset::clone(data_root, instance_id, &source, &target, &name)?;
            println!(
                "{}",
                tf(
                    "saveset.cloned",
                    &[("source", source), ("id", cloned.id), ("name", cloned.name)]
                )
            );
            Ok(())
        }
        SavesetCommand::Rename { id, name } => {
            let renamed = saveset::rename(data_root, instance_id, &id, &name)?;
            println!(
                "{}",
                tf(
                    "saveset.renamed",
                    &[("id", renamed.id), ("name", renamed.name)]
                )
            );
            Ok(())
        }
        SavesetCommand::Delete { id, yes } => {
            let set = saveset::load(data_root, instance_id, &id)?;
            println!("{}", t("saveset.delete.confirm.title"));
            println!(
                "{}",
                tf(
                    "saveset.delete.confirm.body",
                    &[("name", set.name), ("id", id.clone())]
                )
            );
            if !ask(yes)? {
                return cancelled();
            }
            saveset::delete(data_root, instance_id, &id)?;
            println!("{}", tf("saveset.deleted", &[("id", id)]));
            Ok(())
        }
        SavesetCommand::Activate { id } => {
            let report = saveset::activate(data_root, instance_id, &id)?;
            println!("{}", tf("saveset.activated", &[("id", report.save_set)]));
            if let Some(backup) = &report.backup {
                println!(
                    "{}",
                    tf(
                        "saveset.activate.backup",
                        &[("path", backup.display().to_string())]
                    )
                );
            }
            Ok(())
        }
        SavesetCommand::Export { id, output, force } => {
            let report = saveset::export(data_root, instance_id, &id, &output, force)?;
            println!(
                "{}",
                tf(
                    "saveset.exported",
                    &[
                        ("id", report.save_set),
                        ("path", report.path.display().to_string()),
                        ("files", report.files.to_string())
                    ]
                )
            );
            Ok(())
        }
        SavesetCommand::Import { file, id, name } => {
            let report = saveset::import(
                data_root,
                instance_id,
                &file,
                id.as_deref(),
                name.as_deref(),
            )?;
            println!(
                "{}",
                tf(
                    "saveset.imported",
                    &[
                        ("id", report.save_set.id),
                        ("name", report.save_set.name),
                        ("files", report.files.to_string())
                    ]
                )
            );
            Ok(())
        }
        SavesetCommand::Open { id } => {
            let dir = saveset::open_folder(data_root, instance_id, &id)?;
            println!(
                "{}",
                tf("saveset.opened", &[("path", dir.display().to_string())])
            );
            Ok(())
        }
        SavesetCommand::Detach { yes } => {
            println!("{}", t("saveset.detach.confirm.title"));
            println!("{}", t("saveset.detach.confirm.body"));
            if !ask(yes)? {
                return cancelled();
            }
            let report = saveset::detach(data_root, instance_id)?;
            println!("{}", tf("saveset.detached", &[("id", report.save_set)]));
            Ok(())
        }
        SavesetCommand::Adopt { name } => {
            let name = name.unwrap_or_else(|| t("saveset.original.name"));
            let report = saveset::adopt(data_root, instance_id, &name)?;
            println!(
                "{}",
                tf(
                    "saveset.adopted",
                    &[("id", report.save_set.id), ("name", report.save_set.name)]
                )
            );
            if let Some(backup) = &report.backup {
                println!(
                    "{}",
                    tf(
                        "saveset.adopt.backup",
                        &[("path", backup.display().to_string())]
                    )
                );
            }
            Ok(())
        }
        SavesetCommand::SwitchMode { mode } => {
            let mode = match mode.as_str() {
                "keep" => ProfileSwitchSaves::Keep,
                "follow_profile" => ProfileSwitchSaves::FollowProfile,
                _ => {
                    return Err(CliError::Message(tf(
                        "saveset.switch_mode.invalid",
                        &[("mode", mode)],
                    )));
                }
            };
            let updated = instance::set_profile_switch_saves(data_root, instance_id, mode)?;
            println!(
                "{}",
                tf(
                    "saveset.switch_mode.done",
                    &[("mode", switch_mode_label(updated.profile_switch_saves))]
                )
            );
            Ok(())
        }
    }
}
