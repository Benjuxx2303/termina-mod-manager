use super::*;
use fh2mm_core::Error;
use fh2mm_core::{config, game, instance, saveset, steam};

pub(crate) fn run_instance(data_root: &Path, command: InstanceCommand) -> Result<()> {
    match command {
        InstanceCommand::Add {
            name,
            game_dir,
            id,
            game,
        } => {
            let detected = game_dir.is_none();
            let game_dir = match game_dir {
                Some(dir) => dir,
                None => {
                    let app_id = match &game {
                        Some(id) => game::load(data_root, id)?.steam_app_id,
                        None => game::builtin(game::FH2_TERMINA_ID)
                            .and_then(|definition| definition.steam_app_id),
                    }
                    .ok_or(Error::SteamNotFound)?;
                    steam::detect_game(app_id)?
                        .ok_or(Error::SteamNotFound)?
                        .game_dir
                }
            };
            let game_id = match game {
                Some(id) => id,
                None => {
                    let definition = game::detect(data_root, &game_dir)?;
                    if game::load(data_root, &definition.id).is_err() {
                        definition.write(data_root)?;
                        println!(
                            "{}",
                            tf("game.wizard.saved", &[("id", definition.id.clone())])
                        );
                    }
                    definition.id
                }
            };
            let default_profile_name = t("profile.default_name");
            let created = instance::create_with_id_named_for_game(
                data_root,
                id.as_deref(),
                &name,
                &game_dir,
                &game_id,
                &default_profile_name,
            )?;
            update_active_after_add(data_root, &created.id)?;
            if detected {
                println!("{}", t("instance.detected"));
            }
            println!(
                "{}",
                tf(
                    "instance.created",
                    &[
                        ("id", created.id.clone()),
                        ("path", created.game_dir.display().to_string())
                    ]
                )
            );
            let original_name = t("saveset.original.name");
            match saveset::adopt(data_root, &created.id, &original_name) {
                Ok(report) => println!(
                    "{}",
                    tf(
                        "saveset.adopted",
                        &[("id", report.save_set.id), ("name", report.save_set.name),]
                    )
                ),
                Err(err) => println!(
                    "{}",
                    tf(
                        "common.warning_message",
                        &[("text", tr().error_message(&err))]
                    )
                ),
            }
            Ok(())
        }
        InstanceCommand::List => {
            let config = config::load(data_root)?;
            let mut instances = instance::list(data_root)?;
            instance::sort_by_order(&mut instances, &config.instance_order);
            if instances.is_empty() {
                println!("{}", t("instance.empty"));
                return Ok(());
            }
            for item in instances {
                let marker = if config.active_instance.as_deref() == Some(item.id.as_str()) {
                    "*"
                } else {
                    " "
                };
                println!(
                    "{}",
                    tf(
                        "instance.list_line",
                        &[
                            ("marker", marker.to_string()),
                            ("id", item.id.clone()),
                            ("name", item.name.clone())
                        ]
                    )
                );
                println!(
                    "{}",
                    tf(
                        "instance.list_detail",
                        &[
                            ("path", item.game_dir.display().to_string()),
                            ("profile", item.active_profile.clone())
                        ]
                    )
                );
            }
            Ok(())
        }
        InstanceCommand::Use { id } => {
            instance::load(data_root, &id)?;
            config::set_active_instance(data_root, &id)?;
            println!("{}", tf("instance.active", &[("id", id)]));
            Ok(())
        }
        InstanceCommand::Edit {
            id,
            game_dir,
            new_id,
            steam_app_id,
            clear_steam_app_id,
        } => {
            let mut instance = instance::load(data_root, &id)?;
            if let Some(dir) = game_dir {
                instance = instance::set_game_dir(data_root, &instance.id, &dir)?;
            }
            if let Some(target) = new_id {
                instance = instance::rename_id(data_root, &instance.id, &target)?;
            }
            if clear_steam_app_id {
                instance = instance::set_steam_app_id(data_root, &instance.id, None)?;
            } else if let Some(app_id) = steam_app_id {
                instance = instance::set_steam_app_id(data_root, &instance.id, Some(app_id))?;
            }
            println!("{}", tf("instance.edit.done", &[("id", instance.id)]));
            Ok(())
        }
        InstanceCommand::Order { ids } => {
            let order = config::set_instance_order(data_root, &ids)?;
            println!(
                "{}",
                tf("instance.order.saved", &[("order", order.join(", "))])
            );
            Ok(())
        }
        InstanceCommand::Delete { id, yes } => {
            let instance = instance::load(data_root, &id)?;
            println!("{}", t("instance.delete.confirm.title"));
            println!(
                "{}",
                tf(
                    "instance.delete.confirm.body",
                    &[("name", instance.name), ("id", id.clone())]
                )
            );
            println!("{}", t("instance.delete.confirm.note"));
            if !ask(yes)? {
                return cancelled();
            }
            instance::delete(data_root, &id)?;
            println!("{}", tf("instance.deleted", &[("id", id)]));
            Ok(())
        }
    }
}

/// Keeps the active instance in `config.toml` pointing at something valid.
pub(crate) fn update_active_after_add(data_root: &Path, new_id: &str) -> Result<()> {
    let mut config = config::load(data_root)?;
    let current_is_valid = config
        .active_instance
        .as_deref()
        .is_some_and(|id| instance::load(data_root, id).is_ok());
    if !current_is_valid {
        config.active_instance = Some(new_id.to_string());
        config::save(data_root, &config)?;
    }
    Ok(())
}
