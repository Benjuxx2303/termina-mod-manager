use super::*;

use tempfile::TempDir;

fn setup() -> (TempDir, PathBuf, instance::Instance) {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let game_dir = tmp.path().join("game");
    fs::create_dir_all(&data_root).unwrap();
    fs::create_dir_all(&game_dir).unwrap();
    let instance = instance::create(&data_root, "Test", &game_dir).unwrap();
    (tmp, data_root, instance)
}

#[test]
fn creates_and_lists_profiles() {
    let (_tmp, data_root, instance) = setup();

    let created = create(&data_root, &instance.id, "second", "Segundo").unwrap();

    assert_eq!(created.id, "second");
    assert_eq!(created.name, "Segundo");
    assert!(created.mods.is_empty());
    let ids: Vec<_> = list(&data_root, &instance.id)
        .unwrap()
        .into_iter()
        .map(|profile| profile.id)
        .collect();
    assert_eq!(ids, ["default", "second"]);
}

#[test]
fn blank_name_falls_back_to_id() {
    let (_tmp, data_root, instance) = setup();

    let created = create(&data_root, &instance.id, "spaced", "   ").unwrap();

    assert_eq!(created.name, "spaced");
}

#[test]
fn rejects_invalid_profile_id() {
    let (_tmp, data_root, instance) = setup();

    let result = create(&data_root, &instance.id, "Bad Id", "Name");

    assert!(matches!(result, Err(Error::InvalidId(_))));
}

#[test]
fn rejects_duplicate_profile() {
    let (_tmp, data_root, instance) = setup();

    let result = create(&data_root, &instance.id, "default", "Again");

    assert!(matches!(result, Err(Error::AlreadyExists { .. })));
}

#[test]
fn activating_updates_instance_file() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "second", "Segundo").unwrap();

    activate(&data_root, &instance.id, "second").unwrap();

    let reloaded = instance::load(&data_root, &instance.id).unwrap();
    assert_eq!(reloaded.active_profile, "second");
}

#[test]
fn activating_missing_profile_fails() {
    let (_tmp, data_root, instance) = setup();

    let result = activate(&data_root, &instance.id, "missing");

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn clone_copies_mods_and_save_set_link() {
    let (_tmp, data_root, instance) = setup();
    let source_dir = profile_dir(&data_root, &instance.id, "default");

    let mut source = load(&data_root, &instance.id, "default").unwrap();
    source.mods.push(ProfileMod {
        id: "better-saves".to_string(),
        enabled: true,
    });
    source.save_set = Some("original".to_string());
    source.write(&source_dir).unwrap();

    let cloned = clone(&data_root, &instance.id, "default", "copy", None).unwrap();

    assert_eq!(cloned.id, "copy");
    assert_eq!(
        cloned.name,
        format!("{} (copia)", instance::DEFAULT_PROFILE_NAME)
    );
    assert_eq!(cloned.mods, source.mods);
    assert_eq!(cloned.save_set, source.save_set);
    assert_eq!(load(&data_root, &instance.id, "copy").unwrap(), cloned);
    assert!(!paths::saves_dir(&profile_dir(&data_root, &instance.id, "copy")).exists());
}

#[test]
fn clone_accepts_custom_name() {
    let (_tmp, data_root, instance) = setup();

    let cloned = clone(
        &data_root,
        &instance.id,
        "default",
        "copy",
        Some("  Mi copia  "),
    )
    .unwrap();

    assert_eq!(cloned.name, "Mi copia");
}

#[test]
fn clone_rejects_same_id() {
    let (_tmp, data_root, instance) = setup();

    let result = clone(&data_root, &instance.id, "default", "default", None);

    assert!(matches!(result, Err(Error::InvalidOperation(_))));
}

#[test]
fn clone_rejects_existing_target() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "second", "Segundo").unwrap();

    let result = clone(&data_root, &instance.id, "default", "second", None);

    assert!(matches!(result, Err(Error::AlreadyExists { .. })));
}

#[test]
fn clone_missing_source_fails() {
    let (_tmp, data_root, instance) = setup();

    let result = clone(&data_root, &instance.id, "missing", "copy", None);

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn renames_a_profile_without_changing_its_id() {
    let (_tmp, data_root, instance) = setup();

    let renamed = rename(&data_root, &instance.id, "default", "  Mi perfil  ").unwrap();

    assert_eq!(renamed.id, "default");
    assert_eq!(renamed.name, "Mi perfil");
    let loaded = load(&data_root, &instance.id, "default").unwrap();
    assert_eq!(loaded.name, "Mi perfil");
    assert_eq!(loaded.id, "default");
}

#[test]
fn rename_rejects_blank_names() {
    let (_tmp, data_root, instance) = setup();

    let result = rename(&data_root, &instance.id, "default", "   ");

    assert!(matches!(result, Err(Error::InvalidName(_))));
}

#[test]
fn renaming_missing_profile_fails() {
    let (_tmp, data_root, instance) = setup();

    let result = rename(&data_root, &instance.id, "missing", "Name");

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn deletes_inactive_profile() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "second", "Segundo").unwrap();
    let dir = profile_dir(&data_root, &instance.id, "second");

    delete(&data_root, &instance.id, "second").unwrap();

    assert!(!dir.exists());
    assert_eq!(list(&data_root, &instance.id).unwrap().len(), 1);
}

#[test]
fn refuses_to_delete_active_profile() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "second", "Segundo").unwrap();

    let result = delete(&data_root, &instance.id, "default");

    assert!(matches!(result, Err(Error::ActiveProfile(_))));
}

#[test]
fn refuses_to_delete_the_only_profile_because_it_is_active() {
    let (_tmp, data_root, instance) = setup();

    let result = delete(&data_root, &instance.id, "default");

    assert!(matches!(result, Err(Error::ActiveProfile(_))));
}

#[test]
fn deleting_missing_profile_fails() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "second", "Segundo").unwrap();

    let result = delete(&data_root, &instance.id, "missing");

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn parses_design_example() {
    let text = r#"
id = "default"
name = "Predeterminado"

[[mods]]
id = "better-saves"
enabled = true

[[mods]]
id = "quick-save"
enabled = false
"#;

    let profile: Profile = toml::from_str(text).unwrap();

    assert_eq!(profile.id, "default");
    assert_eq!(
        profile.mods,
        vec![
            ProfileMod {
                id: "better-saves".to_string(),
                enabled: true,
            },
            ProfileMod {
                id: "quick-save".to_string(),
                enabled: false,
            },
        ]
    );
}

#[test]
fn enabled_defaults_to_true() {
    let text = r#"
id = "default"
name = "Predeterminado"

[[mods]]
id = "no-flag"
"#;

    let profile: Profile = toml::from_str(text).unwrap();

    assert!(profile.mods[0].enabled);
}

fn install_mod(data_root: &Path, instance_id: &str, id: &str) {
    let instance = instance::load(data_root, instance_id).unwrap();
    let library_dir = paths::game_library_dir(data_root, &instance.game);
    let installed = modpack::Mod {
        id: id.to_string(),
        name: id.to_string(),
        version: String::new(),
        source_archive: None,
        imported_at: String::new(),
        notes: String::new(),
        kind: modpack::ModKind::Unknown,
        ignored_files: Vec::new(),
        files: Vec::new(),
    };
    installed
        .write_to(&paths::mod_dir(&library_dir, id))
        .unwrap();
}

#[test]
fn adds_installed_mods_enabled() {
    let (_tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    install_mod(&data_root, &instance.id, "beta");

    let profile = add_mod(&data_root, &instance.id, "default", "alpha").unwrap();
    let profile = add_mod(&data_root, &instance.id, &profile.id, "beta").unwrap();

    assert_eq!(
        profile.mods,
        vec![
            ProfileMod {
                id: "alpha".to_string(),
                enabled: true,
            },
            ProfileMod {
                id: "beta".to_string(),
                enabled: true,
            },
        ]
    );
    assert_eq!(load(&data_root, &instance.id, "default").unwrap(), profile);
}

#[test]
fn add_mod_rejects_unknown_mod() {
    let (_tmp, data_root, instance) = setup();

    let result = add_mod(&data_root, &instance.id, "default", "missing");

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn add_mod_rejects_duplicates() {
    let (_tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();

    let result = add_mod(&data_root, &instance.id, "default", "alpha");

    assert!(matches!(result, Err(Error::AlreadyExists { .. })));
}

#[test]
fn toggles_mod_enabled_state() {
    let (_tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();

    let disabled = set_enabled(&data_root, &instance.id, "default", "alpha", false).unwrap();
    assert!(!disabled.mods[0].enabled);
    assert!(!load(&data_root, &instance.id, "default").unwrap().mods[0].enabled);

    let enabled = set_enabled(&data_root, &instance.id, "default", "alpha", true).unwrap();
    assert!(enabled.mods[0].enabled);
}

#[test]
fn toggling_mod_outside_profile_fails() {
    let (_tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");

    let result = set_enabled(&data_root, &instance.id, "default", "alpha", false);

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn removes_mods_from_profile() {
    let (_tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();

    let profile = remove_mod(&data_root, &instance.id, "default", "alpha").unwrap();

    assert!(profile.mods.is_empty());
    assert!(
        load(&data_root, &instance.id, "default")
            .unwrap()
            .mods
            .is_empty()
    );
}

#[test]
fn removing_absent_mod_fails() {
    let (_tmp, data_root, instance) = setup();

    let result = remove_mod(&data_root, &instance.id, "default", "alpha");

    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn moves_mod_to_one_based_position() {
    let (_tmp, data_root, instance) = setup();
    for id in ["alpha", "beta", "gamma"] {
        install_mod(&data_root, &instance.id, id);
        add_mod(&data_root, &instance.id, "default", id).unwrap();
    }

    let profile = move_mod(&data_root, &instance.id, "default", "gamma", 1).unwrap();

    let ids: Vec<_> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids, ["gamma", "alpha", "beta"]);
    assert_eq!(load(&data_root, &instance.id, "default").unwrap(), profile);
}

fn installed_mod(id: &str, version: &str) -> modpack::Mod {
    modpack::Mod {
        id: id.to_string(),
        name: id.to_string(),
        version: version.to_string(),
        source_archive: None,
        imported_at: String::new(),
        notes: String::new(),
        kind: modpack::ModKind::Unknown,
        ignored_files: Vec::new(),
        files: vec![modpack::ModFile {
            path: format!("www/js/plugins/{id}.js"),
            hash: format!("hash-{id}"),
        }],
    }
}

#[test]
fn exports_and_imports_profile_without_saves() {
    let (tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();
    let archive = tmp.path().join("perfil.fh2profile");

    let exported = export(&data_root, &instance.id, "default", &archive, false).unwrap();
    assert_eq!(exported.mods, 1);
    assert!(archive.is_file());
    let text = fs::read_to_string(&archive).unwrap();
    assert!(text.contains("format = \"fh2profile\""));
    assert!(!text.contains("save"));

    let imported = import(&data_root, &instance.id, &archive, Some("copy"), None).unwrap();

    assert_eq!(imported.profile.id, "copy");
    assert_eq!(imported.profile.name, instance::DEFAULT_PROFILE_NAME);
    assert_eq!(imported.profile.mods.len(), 1);
    assert_eq!(imported.profile.mods[0].id, "alpha");
    assert!(imported.skipped_mods.is_empty());
    assert_eq!(imported.profile.save_set, None);
    assert_eq!(
        load(&data_root, &instance.id, "copy").unwrap(),
        imported.profile
    );
}

#[test]
fn export_records_versions_and_hashes() {
    let (tmp, data_root, instance) = setup();
    let library_dir = paths::game_library_dir(
        &data_root,
        &instance::load(&data_root, &instance.id).unwrap().game,
    );
    installed_mod("alpha", "1.9.1").write(&library_dir).unwrap();
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();
    let archive = tmp.path().join("perfil.fh2profile");

    export(&data_root, &instance.id, "default", &archive, false).unwrap();

    let text = fs::read_to_string(&archive).unwrap();
    let parsed: ProfileFile = toml::from_str(&text).unwrap();
    assert_eq!(parsed.version, PROFILE_FILE_VERSION);
    assert_eq!(parsed.mods[0].version, "1.9.1");
    assert!(!parsed.mods[0].hash.is_empty());
    assert!(parsed.mods[0].enabled);
}

#[test]
fn import_derives_a_unique_id() {
    let (tmp, data_root, instance) = setup();
    let archive = tmp.path().join("perfil.fh2profile");
    export(&data_root, &instance.id, "default", &archive, false).unwrap();

    let imported = import(&data_root, &instance.id, &archive, None, None).unwrap();

    assert_eq!(imported.profile.id, "default-2");
}

#[test]
fn import_skips_mods_that_are_not_installed() {
    let (tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    let mut profile = load(&data_root, &instance.id, "default").unwrap();
    profile.mods = vec![
        ProfileMod {
            id: "alpha".to_string(),
            enabled: true,
        },
        ProfileMod {
            id: "ghost".to_string(),
            enabled: false,
        },
    ];
    profile
        .write(&profile_dir(&data_root, &instance.id, "default"))
        .unwrap();
    let archive = tmp.path().join("perfil.fh2profile");
    export(&data_root, &instance.id, "default", &archive, false).unwrap();

    let imported = import(&data_root, &instance.id, &archive, Some("copy"), None).unwrap();

    assert_eq!(imported.skipped_mods, ["ghost"]);
    assert_eq!(imported.profile.mods.len(), 1);
    assert_eq!(imported.profile.mods[0].id, "alpha");
}

#[test]
fn load_file_replaces_working_mods() {
    let (tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    install_mod(&data_root, &instance.id, "beta");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();
    add_mod(&data_root, &instance.id, "default", "beta").unwrap();
    let archive = tmp.path().join("perfil.fh2profile");
    export(&data_root, &instance.id, "default", &archive, false).unwrap();
    remove_mod(&data_root, &instance.id, "default", "alpha").unwrap();

    let report = load_file(&data_root, &instance.id, "default", &archive).unwrap();

    assert!(report.skipped_mods.is_empty());
    let ids: Vec<_> = report
        .profile
        .mods
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(ids, ["alpha", "beta"]);
    assert_eq!(report.profile.id, "default");
}

#[test]
fn load_file_skips_missing_mods() {
    let (tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();
    let archive = tmp.path().join("perfil.fh2profile");
    export(&data_root, &instance.id, "default", &archive, false).unwrap();
    let instance = instance::load(&data_root, &instance.id).unwrap();
    fs::remove_dir_all(paths::mod_dir(
        &paths::game_library_dir(&data_root, &instance.game),
        "alpha",
    ))
    .unwrap();

    let report = load_file(&data_root, &instance.id, "default", &archive).unwrap();

    assert_eq!(report.skipped_mods, ["alpha"]);
    assert!(report.profile.mods.is_empty());
}

#[test]
fn export_refuses_to_overwrite_by_default() {
    let (tmp, data_root, instance) = setup();
    let archive = tmp.path().join("perfil.fh2profile");
    fs::write(&archive, b"existing").unwrap();

    let result = export(&data_root, &instance.id, "default", &archive, false);
    assert!(matches!(result, Err(Error::AlreadyExists { .. })));

    export(&data_root, &instance.id, "default", &archive, true).unwrap();
    assert!(archive.is_file());
    assert_eq!(
        import(&data_root, &instance.id, &archive, None, None)
            .unwrap()
            .profile
            .id,
        "default-2"
    );
}

#[test]
fn import_rejects_files_without_the_format_marker() {
    let (tmp, data_root, instance) = setup();
    let archive = tmp.path().join("perfil.fh2profile");
    fs::write(&archive, "id = \"x\"\nname = \"X\"\n").unwrap();

    let result = import(&data_root, &instance.id, &archive, None, None);

    assert!(matches!(result, Err(Error::ProfileArchive { .. })));
}

#[test]
fn import_rejects_broken_toml() {
    let (tmp, data_root, instance) = setup();
    let archive = tmp.path().join("perfil.fh2profile");
    fs::write(&archive, "format = [").unwrap();

    let result = import(&data_root, &instance.id, &archive, None, None);

    assert!(matches!(result, Err(Error::ProfileArchive { .. })));
}

#[test]
fn import_rejects_existing_explicit_id() {
    let (tmp, data_root, instance) = setup();
    let archive = tmp.path().join("perfil.fh2profile");
    export(&data_root, &instance.id, "default", &archive, false).unwrap();

    let result = import(&data_root, &instance.id, &archive, Some("default"), None);

    assert!(matches!(result, Err(Error::AlreadyExists { .. })));
}

#[test]
fn move_rejects_out_of_range_position() {
    let (_tmp, data_root, instance) = setup();
    install_mod(&data_root, &instance.id, "alpha");
    add_mod(&data_root, &instance.id, "default", "alpha").unwrap();

    for position in [0, 2] {
        let result = move_mod(&data_root, &instance.id, "default", "alpha", position);
        assert!(
            matches!(result, Err(Error::InvalidOperation(_))),
            "position {position} should be rejected"
        );
    }
}

#[test]
fn activating_a_profile_only_follows_its_save_set_when_enabled() {
    let (_tmp, data_root, instance) = setup();
    let second = create(&data_root, &instance.id, "second", "Segundo").unwrap();
    let created = saveset::create(&data_root, &instance.id, "linked", "Linked").unwrap();
    set_save_set(&data_root, &instance.id, &second.id, Some(&created.id)).unwrap();

    // Default `keep`: the saves are not touched.
    let report = activate(&data_root, &instance.id, &second.id).unwrap();
    assert!(report.save_set.is_none());
    assert_eq!(
        instance::load(&data_root, &instance.id)
            .unwrap()
            .active_save_set,
        None
    );

    // `follow_profile`: the linked set becomes active.
    instance::set_profile_switch_saves(&data_root, &instance.id, ProfileSwitchSaves::FollowProfile)
        .unwrap();
    let report = activate(&data_root, &instance.id, "default").unwrap();
    assert!(report.save_set.is_none());
    let report = activate(&data_root, &instance.id, &second.id).unwrap();
    assert_eq!(
        report
            .save_set
            .as_ref()
            .map(|saved| saved.save_set.as_str()),
        Some("linked")
    );
    assert_eq!(
        instance::load(&data_root, &instance.id)
            .unwrap()
            .active_save_set
            .as_deref(),
        Some("linked")
    );
}
