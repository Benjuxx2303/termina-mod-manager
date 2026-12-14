//! Migration tests. They build a schema 1 layout by hand on temporary
//! directories and never touch a real game installation.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::instance::ProfileSwitchSaves;

/// Profile saves used by [`v1_setup`]: (id, name, [(relative path, bytes)]).
type LegacyProfiles<'a> = &'a [(&'a str, &'a str, &'a [(&'a str, &'a [u8])])];

/// Builds a schema 1 instance: saves live inside each profile and the game
/// folder keeps a working copy (copy strategy, so the test also runs outside
/// Windows).
fn v1_setup(profiles: LegacyProfiles<'_>) -> (TempDir, PathBuf, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let game_dir = tmp.path().join("game");
    let instance_dir = paths::instance_dir(&data_root, "steam");
    fs::create_dir_all(game_dir.join("www/save")).unwrap();
    fs::create_dir_all(&instance_dir).unwrap();

    let game_text = game_dir.display().to_string().replace('\\', "/");
    fs::write(
        paths::instance_toml(&instance_dir),
        format!(
            "id = \"steam\"\nname = \"Termina\"\ngame_dir = \"{game_text}\"\n\
             save_strategy = \"copy\"\nactive_profile = \"default\"\n"
        ),
    )
    .unwrap();

    for (id, name, saves) in profiles {
        let dir = paths::profile_dir(&instance_dir, id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            paths::profile_toml(&dir),
            format!("id = \"{id}\"\nname = \"{name}\"\n"),
        )
        .unwrap();
        for &(relative, bytes) in *saves {
            let file = paths::safe_join(&paths::saves_dir(&dir), relative).unwrap();
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
    }

    (tmp, data_root, game_dir)
}

#[test]
fn migrates_profile_saves_into_sets_with_a_full_backup() {
    let (_tmp, data_root, game_dir) = v1_setup(&[
        (
            "default",
            "Predeterminado",
            &[("file52.rpgsave", b"default save")],
        ),
        (
            "second",
            "Segundo",
            &[("nested/file53.rpgsave", b"second save")],
        ),
        ("empty", "Vacío", &[]),
    ]);
    fs::write(game_dir.join("www/save/file52.rpgsave"), b"default save").unwrap();

    let report = run_if_needed(&data_root).unwrap().expect("migration");

    assert_eq!(report.instances, ["steam"]);
    assert_eq!(report.save_sets.len(), 2);
    assert_eq!(report.backups.len(), 1);

    // Backup keeps both profiles untouched.
    let backup = &report.backups[0];
    assert!(
        backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("migration-v2-")
    );
    assert_eq!(
        fs::read(backup.join("profiles/default/saves/file52.rpgsave")).unwrap(),
        b"default save"
    );
    assert_eq!(
        fs::read(backup.join("profiles/second/saves/nested/file53.rpgsave")).unwrap(),
        b"second save"
    );

    // Sets and links.
    assert_eq!(
        saveset::load(&data_root, "steam", "default").unwrap().name,
        "Predeterminado"
    );
    assert_eq!(
        fs::read(
            saveset::saves_dir(&data_root, "steam", "second")
                .unwrap()
                .join("nested/file53.rpgsave")
        )
        .unwrap(),
        b"second save"
    );
    assert!(saveset::load(&data_root, "steam", "empty").is_err());
    assert_eq!(
        profile::load(&data_root, "steam", "default")
            .unwrap()
            .save_set,
        Some("default".to_string())
    );

    // Instance points at the active profile's set, with the new schema.
    let instance = instance::load(&data_root, "steam").unwrap();
    assert_eq!(instance.schema, instance::SCHEMA);
    assert_eq!(instance.active_save_set.as_deref(), Some("default"));
    assert_eq!(instance.profile_switch_saves, ProfileSwitchSaves::Keep);
    assert_eq!(
        fs::read(game_dir.join("www/save/file52.rpgsave")).unwrap(),
        b"default save"
    );
}

#[test]
fn active_profile_without_saves_still_gets_a_set() {
    let (_tmp, data_root, _game_dir) =
        v1_setup(&[("default", "Predeterminado", &[]), ("other", "Otro", &[])]);
    let report = run_if_needed(&data_root).unwrap().expect("migration");

    assert!(saveset::load(&data_root, "steam", "default").is_ok());
    assert!(saveset::load(&data_root, "steam", "other").is_err());
    assert!(report.backups.is_empty(), "there was nothing to back up");
}

#[test]
fn migration_runs_only_once() {
    let (_tmp, data_root, _game_dir) =
        v1_setup(&[("default", "Predeterminado", &[("a.rpgsave", b"a")])]);

    assert!(run_if_needed(&data_root).unwrap().is_some());

    assert!(run_if_needed(&data_root).unwrap().is_none());
}

#[test]
fn fresh_data_does_not_need_migration() {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");

    assert!(run_if_needed(&data_root).unwrap().is_none());
}

/// Builds a schema 2 instance with mods and downloads inside the instance.
fn v2_instance(
    data_root: &Path,
    id: &str,
    game: &str,
    mods: &[(&str, &[u8])],
    downloads: &[(&str, &[u8])],
    profile_mods: &[&str],
) -> PathBuf {
    let instance_dir = paths::instance_dir(data_root, id);
    fs::create_dir_all(&instance_dir).unwrap();
    fs::write(
        paths::instance_toml(&instance_dir),
        format!(
            "id = \"{id}\"\nname = \"{id}\"\ngame_dir = \"C:/games/{id}\"\n\
             game = \"{game}\"\nactive_profile = \"default\"\nschema = 2\n"
        ),
    )
    .unwrap();

    let profile_dir = paths::profile_dir(&instance_dir, "default");
    fs::create_dir_all(&profile_dir).unwrap();
    let mut profile = "id = \"default\"\nname = \"Default\"\n".to_string();
    for mod_id in profile_mods {
        profile.push_str(&format!("\n[[mods]]\nid = \"{mod_id}\"\nenabled = true\n"));
    }
    fs::write(paths::profile_toml(&profile_dir), profile).unwrap();

    for (mod_id, data) in mods {
        write_mod(&instance_dir, mod_id, data);
    }
    for (name, data) in downloads {
        let dir = paths::downloads_dir(&instance_dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), data).unwrap();
    }
    instance_dir
}

fn write_mod(base: &Path, id: &str, data: &[u8]) {
    let mod_dir = paths::mod_dir(base, id);
    let file = paths::safe_join(&paths::mod_files_dir(&mod_dir), "www/file.js").unwrap();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, data).unwrap();
    fs::write(
        paths::mod_toml(&mod_dir),
        format!(
            "id = \"{id}\"\nname = \"{id}\"\n\n[[files]]\npath = \"www/file.js\"\nhash = \"{}\"\n",
            blake3::hash(data).to_hex()
        ),
    )
    .unwrap();
}

fn library(data_root: &Path, game: &str) -> PathBuf {
    paths::game_library_dir(data_root, game)
}

#[test]
fn moves_instance_mods_to_the_shared_game_library() {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let instance_dir = v2_instance(
        &data_root,
        "steam",
        "fh2-termina",
        &[("alpha", b"A")],
        &[("alpha.zip", b"zip")],
        &["alpha"],
    );

    let report = run_if_needed(&data_root).unwrap().expect("migration");

    assert_eq!(report.mods, 1);
    let library = library(&data_root, "fh2-termina");
    assert_eq!(
        fs::read(paths::mod_files_dir(&paths::mod_dir(&library, "alpha")).join("www/file.js"))
            .unwrap(),
        b"A"
    );
    assert!(paths::downloads_dir(&library).join("alpha.zip").is_file());
    assert!(!paths::mods_dir(&instance_dir).exists());
    assert!(!paths::downloads_dir(&instance_dir).exists());

    let instance = instance::load(&data_root, "steam").unwrap();
    assert_eq!(instance.schema, instance::SCHEMA);
    assert_eq!(
        profile::load(&data_root, "steam", "default").unwrap().mods[0].id,
        "alpha"
    );

    let backup = report
        .backups
        .iter()
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("migration-v3-"))
        })
        .expect("v3 backup");
    assert_eq!(
        fs::read(backup.join("mods/alpha/files/www/file.js")).unwrap(),
        b"A"
    );

    assert!(
        run_if_needed(&data_root).unwrap().is_none(),
        "the v3 migration must run only once"
    );
}

#[test]
fn identical_mods_from_two_instances_are_stored_once() {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    v2_instance(
        &data_root,
        "first",
        "fh2-termina",
        &[("alpha", b"A")],
        &[],
        &["alpha"],
    );
    v2_instance(
        &data_root,
        "second",
        "fh2-termina",
        &[("alpha", b"A")],
        &[],
        &["alpha"],
    );

    let report = run_if_needed(&data_root).unwrap().expect("migration");

    assert_eq!(report.mods, 1, "the duplicate copy must be discarded");
    let library = library(&data_root, "fh2-termina");
    assert_eq!(modpack::list(&library).unwrap().len(), 1);
    for instance_id in ["first", "second"] {
        assert_eq!(
            profile::load(&data_root, instance_id, "default")
                .unwrap()
                .mods[0]
                .id,
            "alpha"
        );
    }
}

#[test]
fn different_mods_with_the_same_id_are_renamed() {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    v2_instance(
        &data_root,
        "first",
        "fh2-termina",
        &[("alpha", b"A")],
        &[],
        &["alpha"],
    );
    v2_instance(
        &data_root,
        "second",
        "fh2-termina",
        &[("alpha", b"B")],
        &[],
        &["alpha"],
    );

    let report = run_if_needed(&data_root).unwrap().expect("migration");

    assert_eq!(report.mods, 2);
    let library = library(&data_root, "fh2-termina");
    let mut ids: Vec<String> = modpack::list(&library)
        .unwrap()
        .into_iter()
        .map(|installed| installed.id)
        .collect();
    ids.sort();
    assert_eq!(ids, ["alpha", "alpha-second"]);
    assert_eq!(
        fs::read(paths::mod_files_dir(&paths::mod_dir(&library, "alpha")).join("www/file.js"))
            .unwrap(),
        b"A"
    );
    assert_eq!(
        fs::read(
            paths::mod_files_dir(&paths::mod_dir(&library, "alpha-second")).join("www/file.js")
        )
        .unwrap(),
        b"B"
    );
    assert_eq!(
        profile::load(&data_root, "first", "default").unwrap().mods[0].id,
        "alpha"
    );
    assert_eq!(
        profile::load(&data_root, "second", "default").unwrap().mods[0].id,
        "alpha-second"
    );
}

#[test]
fn different_games_get_separate_libraries() {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    v2_instance(
        &data_root,
        "one",
        "fh2-termina",
        &[("alpha", b"A")],
        &[],
        &["alpha"],
    );
    v2_instance(
        &data_root,
        "two",
        "other-game",
        &[("alpha", b"B")],
        &[],
        &["alpha"],
    );

    run_if_needed(&data_root).unwrap().expect("migration");

    let first = library(&data_root, "fh2-termina");
    let second = library(&data_root, "other-game");
    assert_eq!(
        fs::read(paths::mod_files_dir(&paths::mod_dir(&first, "alpha")).join("www/file.js"))
            .unwrap(),
        b"A"
    );
    assert_eq!(
        fs::read(paths::mod_files_dir(&paths::mod_dir(&second, "alpha")).join("www/file.js"))
            .unwrap(),
        b"B"
    );
    assert_eq!(
        profile::load(&data_root, "one", "default").unwrap().mods[0].id,
        "alpha"
    );
    assert_eq!(
        profile::load(&data_root, "two", "default").unwrap().mods[0].id,
        "alpha"
    );
}
