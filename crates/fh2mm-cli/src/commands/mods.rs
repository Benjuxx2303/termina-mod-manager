use super::*;
use fh2mm_core::Error;
use fh2mm_core::{archive, instance, modpack, paths, profile};

pub(crate) fn run_mod(data_root: &Path, instance_id: &str, command: ModCommand) -> Result<()> {
    match command {
        ModCommand::Import {
            file,
            id,
            name,
            prefix,
        } => {
            let options = archive::ImportOptions { id, name, prefix };
            let report = archive::import(data_root, instance_id, &file, &options)?;
            let installed = &report.installed;
            let root = if report.root.is_empty() {
                t("mod.import.no_root")
            } else {
                tf("mod.import.root", &[("root", report.root.clone())])
            };
            println!(
                "{}",
                tf(
                    "mod.import.done",
                    &[
                        ("id", installed.id.clone()),
                        ("files", files_label(installed.files.len())),
                        ("root", root)
                    ]
                )
            );
            if !installed.ignored_files.is_empty() {
                println!(
                    "{}",
                    tf(
                        "mod.import.ignored",
                        &[("files", installed.ignored_files.join(", "))]
                    )
                );
            }
            Ok(())
        }
        ModCommand::List => {
            let instance = instance::load(data_root, instance_id)?;
            let library_dir = paths::game_library_dir(data_root, &instance.game);
            let mods = modpack::list(&library_dir)?;
            if mods.is_empty() {
                println!("{}", t("mod.list.empty"));
                return Ok(());
            }
            for item in mods {
                let version = if item.version.is_empty() {
                    String::new()
                } else {
                    tf("mod.version", &[("version", item.version.clone())])
                };
                println!(
                    "{}",
                    tf(
                        "mod.list.item",
                        &[
                            ("id", item.id.clone()),
                            ("name", item.name.clone()),
                            ("version", version),
                            ("kind", kind_label(item.kind)),
                            ("files", files_label(item.files.len()))
                        ]
                    )
                );
            }
            Ok(())
        }
    }
}

pub(crate) fn print_profile_mods(
    data_root: &Path,
    instance_id: &str,
    profile_id: &str,
) -> Result<()> {
    let profile = profile::load(data_root, instance_id, profile_id)?;
    let instance = instance::load(data_root, instance_id)?;
    let library_dir = paths::game_library_dir(data_root, &instance.game);

    if profile.mods.is_empty() {
        println!(
            "{}",
            tf("profile.mods.empty", &[("id", profile.id.clone())])
        );
    } else {
        println!(
            "{}",
            tf(
                "profile.mods.title",
                &[("name", profile.name.clone()), ("id", profile.id.clone())]
            )
        );
        for (index, entry) in profile.mods.iter().enumerate() {
            let mark = if entry.enabled { "x" } else { " " };
            match modpack::load(&library_dir, &entry.id) {
                Ok(installed) => println!(
                    "{}",
                    tf(
                        "profile.mods.line",
                        &[
                            ("index", (index + 1).to_string()),
                            ("mark", mark.to_string()),
                            ("id", entry.id.clone()),
                            ("name", installed.name),
                            ("kind", kind_label(installed.kind)),
                            ("files", files_label(installed.files.len()))
                        ]
                    )
                ),
                Err(Error::NotFound { .. }) => {
                    println!(
                        "{}",
                        tf(
                            "profile.mods.missing_line",
                            &[
                                ("index", (index + 1).to_string()),
                                ("mark", mark.to_string()),
                                ("id", entry.id.clone()),
                                ("not_installed", t("profile.mods.not_installed"))
                            ]
                        )
                    );
                }
                Err(err) => return Err(err.into()),
            }
        }
    }

    let outside: Vec<String> = modpack::list(&library_dir)?
        .into_iter()
        .filter(|installed| !profile.mods.iter().any(|entry| entry.id == installed.id))
        .map(|installed| installed.id)
        .collect();
    if !outside.is_empty() {
        println!(
            "{}",
            tf("profile.outside.hint", &[("ids", outside.join(", "))])
        );
    }
    println!("{}", t("profile.apply_hint"));
    Ok(())
}
