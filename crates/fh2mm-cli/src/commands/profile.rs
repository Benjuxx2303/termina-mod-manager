use super::mods::print_profile_mods;
use super::*;
use fh2mm_core::{instance, profile, snapshot};
use std::path::PathBuf;

pub(crate) fn run_profile(
    data_root: &Path,
    instance_id: &str,
    command: ProfileCommand,
) -> Result<()> {
    match command {
        ProfileCommand::Create { id, name } => {
            let name = name.as_deref().unwrap_or(&id);
            let created = profile::create(data_root, instance_id, &id, name)?;
            println!(
                "{}",
                tf(
                    "profile.created",
                    &[("id", created.id.clone()), ("name", created.name.clone())]
                )
            );
            Ok(())
        }
        ProfileCommand::List => list_profiles(data_root, instance_id),
        ProfileCommand::Mods { profile } => {
            let profile_id = match profile {
                Some(id) => id,
                None => instance::load(data_root, instance_id)?.active_profile,
            };
            print_profile_mods(data_root, instance_id, &profile_id)
        }
        ProfileCommand::AddMod { id } => {
            let profile_id = instance::load(data_root, instance_id)?.active_profile;
            profile::add_mod(data_root, instance_id, &profile_id, &id)?;
            println!(
                "{}",
                tf(
                    "profile.mod.added",
                    &[("id", id.clone()), ("profile", profile_id.clone())]
                )
            );
            print_profile_mods(data_root, instance_id, &profile_id)
        }
        ProfileCommand::RemoveMod { id } => {
            let profile_id = instance::load(data_root, instance_id)?.active_profile;
            profile::remove_mod(data_root, instance_id, &profile_id, &id)?;
            println!(
                "{}",
                tf(
                    "profile.mod.removed",
                    &[("id", id.clone()), ("profile", profile_id.clone())]
                )
            );
            print_profile_mods(data_root, instance_id, &profile_id)
        }
        ProfileCommand::Enable { id } => {
            let profile_id = instance::load(data_root, instance_id)?.active_profile;
            profile::set_enabled(data_root, instance_id, &profile_id, &id, true)?;
            println!(
                "{}",
                tf(
                    "profile.mod.enabled",
                    &[("id", id.clone()), ("profile", profile_id.clone())]
                )
            );
            print_profile_mods(data_root, instance_id, &profile_id)
        }
        ProfileCommand::Disable { id } => {
            let profile_id = instance::load(data_root, instance_id)?.active_profile;
            profile::set_enabled(data_root, instance_id, &profile_id, &id, false)?;
            println!(
                "{}",
                tf(
                    "profile.mod.disabled",
                    &[("id", id.clone()), ("profile", profile_id.clone())]
                )
            );
            print_profile_mods(data_root, instance_id, &profile_id)
        }
        ProfileCommand::Move { id, position } => {
            let profile_id = instance::load(data_root, instance_id)?.active_profile;
            profile::move_mod(data_root, instance_id, &profile_id, &id, position)?;
            println!(
                "{}",
                tf(
                    "profile.mod.moved",
                    &[
                        ("id", id.clone()),
                        ("position", position.to_string()),
                        ("profile", profile_id.clone())
                    ]
                )
            );
            print_profile_mods(data_root, instance_id, &profile_id)
        }
        ProfileCommand::Clone {
            source,
            target,
            name,
        } => clone_profile(data_root, instance_id, source, target, name),
        ProfileCommand::Delete { id, yes } => delete_profile(data_root, instance_id, id, yes),
        ProfileCommand::Activate { id } => activate_profile(data_root, instance_id, id),
        ProfileCommand::Save { name } => save_snapshot(data_root, instance_id, name),
        ProfileCommand::Snapshots => list_snapshots(data_root, instance_id),
        ProfileCommand::Load { snapshot, yes } => {
            load_snapshot(data_root, instance_id, snapshot, yes)
        }
        ProfileCommand::LoadFile { file, yes } => {
            load_profile_file(data_root, instance_id, file, yes)
        }
        ProfileCommand::Restore { yes } => restore_profile(data_root, instance_id, yes),
        ProfileCommand::Export { id, output, force } => {
            let report = profile::export(data_root, instance_id, &id, &output, force)?;
            println!(
                "{}",
                tf(
                    "profile.exported",
                    &[
                        ("profile", report.profile),
                        ("path", report.path.display().to_string())
                    ]
                )
            );
            Ok(())
        }
        ProfileCommand::Import { file, id, name } => {
            import_profile(data_root, instance_id, file, id, name)
        }
        ProfileCommand::SetSaveSet { id, save_set } => {
            profile::set_save_set(data_root, instance_id, &id, Some(&save_set))?;
            println!(
                "{}",
                tf(
                    "profile.save_set.linked",
                    &[("profile", id), ("save_set", save_set)]
                )
            );
            Ok(())
        }
        ProfileCommand::ClearSaveSet { id } => {
            profile::set_save_set(data_root, instance_id, &id, None)?;
            println!("{}", tf("profile.save_set.cleared", &[("profile", id)]));
            Ok(())
        }
    }
}

fn list_profiles(data_root: &Path, instance_id: &str) -> Result<()> {
    let instance = instance::load(data_root, instance_id)?;
    let profiles = profile::list(data_root, instance_id)?;
    if profiles.is_empty() {
        println!("{}", t("profile.empty"));
        return Ok(());
    }
    for item in profiles {
        let marker = if item.id == instance.active_profile {
            "*"
        } else {
            " "
        };
        let enabled = item.mods.iter().filter(|entry| entry.enabled).count();
        println!(
            "{}",
            tf(
                "profile.list_line",
                &[
                    ("marker", marker.to_string()),
                    ("id", item.id.clone()),
                    ("name", item.name.clone()),
                    ("enabled", enabled.to_string()),
                    ("total", item.mods.len().to_string())
                ]
            )
        );
    }
    Ok(())
}

fn clone_profile(
    data_root: &Path,
    instance_id: &str,
    source: String,
    target: String,
    name: Option<String>,
) -> Result<()> {
    let fallback_name = if name.is_none() {
        let source_profile = profile::load(data_root, instance_id, &source)?;
        Some(tf(
            "profile.clone_default_name",
            &[("name", source_profile.name)],
        ))
    } else {
        None
    };
    let cloned = profile::clone(
        data_root,
        instance_id,
        &source,
        &target,
        name.as_deref().or(fallback_name.as_deref()),
    )?;
    println!(
        "{}",
        tf(
            "profile.cloned",
            &[
                ("source", source),
                ("id", cloned.id.clone()),
                ("name", cloned.name.clone())
            ]
        )
    );
    Ok(())
}

fn activate_profile(data_root: &Path, instance_id: &str, id: String) -> Result<()> {
    let report = profile::activate(data_root, instance_id, &id)?;
    println!("{}", tf("profile.active", &[("id", id)]));
    match report.save_set {
        Some(switched) => {
            println!(
                "{}",
                tf("profile.activate.saves", &[("id", switched.save_set)])
            );
            if let Some(backup) = &switched.backup {
                println!(
                    "{}",
                    tf(
                        "profile.activate.backup",
                        &[("path", backup.display().to_string())]
                    )
                );
            }
        }
        None => println!("{}", t("profile.activate.keeps_saves")),
    }
    Ok(())
}

fn list_snapshots(data_root: &Path, instance_id: &str) -> Result<()> {
    let profile_id = instance::load(data_root, instance_id)?.active_profile;
    let infos = snapshot::list(data_root, instance_id, &profile_id)?;
    if infos.is_empty() {
        println!("{}", t("profile.snapshot.empty"));
        return Ok(());
    }
    let latest = infos.last().map(|info| info.id.clone());
    for info in infos {
        let marker = if latest.as_deref() == Some(info.id.as_str()) {
            "*"
        } else {
            " "
        };
        let name = snapshot_name(&info);
        println!(
            "{}",
            tf(
                "profile.snapshot.list_line",
                &[
                    ("marker", marker.to_string()),
                    ("id", info.id.clone()),
                    ("date", info.created_at),
                    ("name", name),
                    ("mods", info.mods.to_string())
                ]
            )
        );
    }
    Ok(())
}

fn load_snapshot(data_root: &Path, instance_id: &str, snapshot: String, yes: bool) -> Result<()> {
    let profile_id = instance::load(data_root, instance_id)?.active_profile;
    if confirm_discard(data_root, instance_id, &profile_id, yes)? {
        return cancelled();
    }
    let info = snapshot::load(data_root, instance_id, &profile_id, &snapshot)?;
    snapshot::apply(data_root, instance_id, &profile_id, &snapshot)?;
    println!(
        "{}",
        tf(
            "profile.snapshot.loaded",
            &[("name", snapshot_title(&info)), ("profile", profile_id)]
        )
    );
    Ok(())
}

fn restore_profile(data_root: &Path, instance_id: &str, yes: bool) -> Result<()> {
    let profile_id = instance::load(data_root, instance_id)?.active_profile;
    let Some(info) = snapshot::latest(data_root, instance_id, &profile_id)? else {
        println!(
            "{}",
            tf(
                "profile.snapshot.none_to_restore",
                &[("profile", profile_id)]
            )
        );
        return Ok(());
    };
    if confirm_discard(data_root, instance_id, &profile_id, yes)? {
        return cancelled();
    }
    snapshot::apply(data_root, instance_id, &profile_id, &info.id)?;
    println!(
        "{}",
        tf(
            "profile.snapshot.restored",
            &[
                ("profile", profile_id),
                ("name", snapshot_name(&info)),
                ("id", info.id)
            ]
        )
    );
    Ok(())
}

fn import_profile(
    data_root: &Path,
    instance_id: &str,
    file: PathBuf,
    id: Option<String>,
    name: Option<String>,
) -> Result<()> {
    let report = profile::import(
        data_root,
        instance_id,
        &file,
        id.as_deref(),
        name.as_deref(),
    )?;
    println!(
        "{}",
        tf(
            "profile.imported",
            &[("name", report.profile.name), ("id", report.profile.id)]
        )
    );
    if !report.skipped_mods.is_empty() {
        println!(
            "{}",
            tf(
                "profile.import_skipped",
                &[("ids", report.skipped_mods.join(", "))]
            )
        );
        println!("{}", t("profile.import_hint"));
    }
    Ok(())
}

fn save_snapshot(data_root: &Path, instance_id: &str, name: Option<String>) -> Result<()> {
    let profile_id = instance::load(data_root, instance_id)?.active_profile;
    let info = snapshot::save(data_root, instance_id, &profile_id, name.as_deref())?;
    if info.automatic {
        println!("{}", tf("profile.snapshot.saved_auto", &[("id", info.id)]));
    } else {
        println!(
            "{}",
            tf(
                "profile.snapshot.saved",
                &[("name", info.name), ("id", info.id)]
            )
        );
    }
    Ok(())
}

fn load_profile_file(data_root: &Path, instance_id: &str, file: PathBuf, yes: bool) -> Result<()> {
    let profile_id = instance::load(data_root, instance_id)?.active_profile;
    if confirm_discard(data_root, instance_id, &profile_id, yes)? {
        return cancelled();
    }
    let report = profile::load_file(data_root, instance_id, &profile_id, &file)?;
    println!(
        "{}",
        tf(
            "profile.snapshot.loaded_file",
            &[
                ("profile", report.profile.id),
                ("path", file.display().to_string())
            ]
        )
    );
    print_skipped_mods(&report.skipped_mods);
    Ok(())
}

fn delete_profile(data_root: &Path, instance_id: &str, id: String, yes: bool) -> Result<()> {
    let profile = profile::load(data_root, instance_id, &id)?;
    println!("{}", t("profile.delete.confirm.title"));
    println!(
        "{}",
        tf(
            "profile.delete.confirm.body",
            &[("name", profile.name), ("id", id.clone())]
        )
    );
    println!("{}", t("profile.delete.confirm.note"));
    if !ask(yes)? {
        return cancelled();
    }
    profile::delete(data_root, instance_id, &id)?;
    println!("{}", tf("profile.deleted", &[("id", id)]));
    Ok(())
}

/// Asks before discarding unsaved changes. Returns `true` when the user
/// cancels and the profile must be left untouched.
pub(crate) fn confirm_discard(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
    yes: bool,
) -> Result<bool> {
    if !snapshot::is_dirty(data_root, instance_id, profile_id)? {
        return Ok(false);
    }
    let profile = profile::load(data_root, instance_id, profile_id)?;
    println!("{}", t("profile.snapshot.discard.title"));
    println!(
        "{}",
        tf(
            "profile.snapshot.discard.body",
            &[("profile", profile.name)]
        )
    );
    Ok(!ask(yes)?)
}

pub(crate) fn snapshot_name(info: &snapshot::SnapshotInfo) -> String {
    if info.automatic {
        t("profile.snapshot.automatic")
    } else {
        info.name.clone()
    }
}

pub(crate) fn snapshot_title(snapshot: &snapshot::Snapshot) -> String {
    if snapshot.automatic {
        t("profile.snapshot.automatic")
    } else {
        snapshot.name.clone()
    }
}

pub(crate) fn print_skipped_mods(ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    println!(
        "{}",
        tf("profile.import_skipped", &[("ids", ids.join(", "))])
    );
    println!("{}", t("profile.import_hint"));
}
