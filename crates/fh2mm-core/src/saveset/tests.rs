//! Tests for save sets. Every test runs on temporary directories and never
//! touches a real game installation.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::export::export_file_name_at;
use super::*;
use crate::error::EntityKind;
use crate::instance::{self, ProfileSwitchSaves};

fn setup() -> (TempDir, PathBuf, Instance) {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let game_dir = tmp.path().join("game");
    fs::create_dir_all(&data_root).unwrap();
    fs::create_dir_all(game_dir.join("www/save")).unwrap();
    let mut instance = instance::create(&data_root, "Test", &game_dir).unwrap();
    instance.profile_switch_saves = ProfileSwitchSaves::Keep;
    instance::save(&data_root, &instance).unwrap();
    (tmp, data_root, instance)
}

fn write_save(dir: &Path, name: &str, contents: &[u8]) {
    let file = dir.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn game_saves(instance: &Instance) -> PathBuf {
    instance.game_dir.join("www/save")
}

#[test]
fn adopt_moves_existing_saves_into_original() {
    let (_tmp, data_root, instance) = setup();
    write_save(&game_saves(&instance), "file52.rpgsave", b"old save");

    let report = adopt(&data_root, &instance.id, "Original").unwrap();

    assert_eq!(report.save_set.id, ORIGINAL_ID);
    assert_eq!(report.save_set.name, "Original");
    assert!(report.adopted_existing);
    assert!(report.backup.is_some());
    let saves = paths::saveset_saves_dir(&paths::saveset_dir(
        &paths::instance_dir(&data_root, &instance.id),
        ORIGINAL_ID,
    ));
    assert_eq!(fs::read(saves.join("file52.rpgsave")).unwrap(), b"old save");
    // The game folder keeps a working copy of the set.
    assert_eq!(
        fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
        b"old save"
    );
    let reloaded = instance::load(&data_root, &instance.id).unwrap();
    assert_eq!(reloaded.active_save_set.as_deref(), Some(ORIGINAL_ID));
}

#[test]
fn adopt_without_saves_creates_an_empty_original() {
    let (_tmp, data_root, instance) = setup();

    let report = adopt(&data_root, &instance.id, "Original").unwrap();

    assert!(!report.adopted_existing);
    assert!(report.backup.is_none());
    assert!(game_saves(&instance).is_dir());
    assert_eq!(list(&data_root, &instance.id).unwrap().len(), 1);
}

#[test]
fn create_clone_rename_and_delete() {
    let (_tmp, data_root, instance) = setup();
    let created = create(&data_root, &instance.id, "first", "First").unwrap();
    assert_eq!(created.name, "First");
    write_save(
        &set_saves(&data_root, &instance.id, "first"),
        "file1.rpgsave",
        b"one",
    );

    let cloned = clone(&data_root, &instance.id, "first", "second", "Second").unwrap();
    assert_eq!(cloned.name, "Second");
    assert_eq!(
        fs::read(set_saves(&data_root, &instance.id, "second").join("file1.rpgsave")).unwrap(),
        b"one"
    );

    rename(&data_root, &instance.id, "second", "Renamed").unwrap();
    assert_eq!(
        load(&data_root, &instance.id, "second").unwrap().name,
        "Renamed"
    );

    delete(&data_root, &instance.id, "second").unwrap();
    assert!(matches!(
        load(&data_root, &instance.id, "second"),
        Err(Error::NotFound {
            kind: EntityKind::SaveSet,
            ..
        })
    ));
}

#[test]
fn active_set_cannot_be_deleted() {
    let (_tmp, data_root, instance) = setup();
    adopt(&data_root, &instance.id, "Original").unwrap();

    let result = delete(&data_root, &instance.id, ORIGINAL_ID);

    assert!(matches!(result, Err(Error::ActiveSaveSet(_))));
}

#[test]
fn activate_switches_the_game_folder_and_backs_up() {
    let (_tmp, data_root, instance) = setup();
    adopt(&data_root, &instance.id, "Original").unwrap();
    write_save(
        &game_saves(&instance),
        "file52.rpgsave",
        b"played in original",
    );
    create(&data_root, &instance.id, "second", "Second").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, "second"),
        "file52.rpgsave",
        b"second save",
    );

    let report = activate(&data_root, &instance.id, "second").unwrap();

    assert_eq!(report.save_set, "second");
    assert!(report.backup.is_some());
    assert_eq!(
        fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
        b"second save"
    );
    assert_eq!(
        fs::read(set_saves(&data_root, &instance.id, ORIGINAL_ID).join("file52.rpgsave")).unwrap(),
        b"played in original"
    );
    assert_eq!(
        instance::load(&data_root, &instance.id)
            .unwrap()
            .active_save_set
            .as_deref(),
        Some("second")
    );
}

#[test]
fn activate_without_adoption_keeps_the_game_saves() {
    let (_tmp, data_root, instance) = setup();
    write_save(&game_saves(&instance), "file52.rpgsave", b"untouched");
    create(&data_root, &instance.id, "second", "Second").unwrap();

    let result = activate(&data_root, &instance.id, "second");

    assert!(matches!(result, Err(Error::SavesNotAdopted)));
    assert_eq!(
        fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
        b"untouched"
    );
}

#[test]
fn detach_copies_the_active_set_and_stops_managing() {
    let (_tmp, data_root, instance) = setup();
    adopt(&data_root, &instance.id, "Original").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, ORIGINAL_ID),
        "file52.rpgsave",
        b"managed",
    );

    detach(&data_root, &instance.id).unwrap();

    assert_eq!(
        fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
        b"managed"
    );
    assert_eq!(
        instance::load(&data_root, &instance.id)
            .unwrap()
            .active_save_set,
        None
    );
    // The set is kept on disk.
    assert!(load(&data_root, &instance.id, ORIGINAL_ID).is_ok());
}

#[test]
fn detach_without_adoption_fails() {
    let (_tmp, data_root, instance) = setup();

    let result = detach(&data_root, &instance.id);

    assert!(matches!(result, Err(Error::SavesNotAdopted)));
}

#[test]
fn export_and_import_round_trip() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "first", "First").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, "first"),
        "nested/file52.rpgsave",
        b"save bytes",
    );
    let archive = data_root.join("first.zip");

    let exported = export(&data_root, &instance.id, "first", &archive, false).unwrap();
    assert_eq!(exported.files, 1);

    let imported = import(&data_root, &instance.id, &archive, Some("roundtrip"), None).unwrap();

    assert_eq!(imported.save_set.id, "roundtrip");
    assert_eq!(imported.files, 1);
    assert_eq!(
        fs::read(set_saves(&data_root, &instance.id, "roundtrip").join("nested/file52.rpgsave"))
            .unwrap(),
        b"save bytes"
    );
}

#[test]
fn export_file_name_joins_slugified_parts_and_stamp() {
    let name = export_file_name_at(
        "Fear & Hunger 2: Termina",
        "Predeterminado",
        "Mi partida",
        "20261204_1644",
    );

    assert_eq!(
        name,
        "fear-hunger-2-termina-predeterminado-mi-partida-20261204_1644.zip"
    );
}

#[test]
fn export_file_name_skips_empty_parts() {
    let name = export_file_name_at("Termina", "!!!", "", "20261204_1644");

    assert_eq!(name, "termina-20261204_1644.zip");
}

#[test]
fn import_rejects_zip_slip_entries() {
    let (_tmp, data_root, instance) = setup();
    let archive = data_root.join("evil.zip");
    let file = File::create(&archive).unwrap();
    let mut zip = ZipWriter::new(file);
    zip.start_file("saveset.toml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"id = \"evil\"\nname = \"Evil\"\n").unwrap();
    zip.start_file("saves/../../escape.rpgsave", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"bad").unwrap();
    zip.finish().unwrap();

    let result = import(&data_root, &instance.id, &archive, None, None);

    assert!(matches!(result, Err(Error::InvalidRelativePath(_))));
    assert!(!data_root.join("escape.rpgsave").exists());
}

#[cfg(windows)]
mod legacy_link {
    use std::os::windows::fs::MetadataExt;

    use super::*;

    fn is_link(path: &Path) -> bool {
        fs::symlink_metadata(path)
            .map(|metadata| metadata.file_attributes() & 0x400 != 0)
            .unwrap_or(false)
    }

    /// Recreates the state left by an older version: the active set holds the
    /// saves and the game folder is a junction pointing at them.
    fn link_game_to_active_set(data_root: &Path, instance: &Instance) {
        create(data_root, &instance.id, ORIGINAL_ID, "Original").unwrap();
        let saves = set_saves(data_root, &instance.id, ORIGINAL_ID);
        write_save(&saves, "file52.rpgsave", b"managed");
        let mut stored = instance::load(data_root, &instance.id).unwrap();
        stored.active_save_set = Some(ORIGINAL_ID.to_string());
        instance::save(data_root, &stored).unwrap();

        fs::remove_dir(game_saves(instance)).unwrap();
        junction::create(&saves, game_saves(instance)).unwrap();
    }

    #[test]
    fn activate_converts_the_legacy_junction() {
        let (_tmp, data_root, instance) = setup();
        link_game_to_active_set(&data_root, &instance);
        create(&data_root, &instance.id, "second", "Second").unwrap();
        write_save(
            &set_saves(&data_root, &instance.id, "second"),
            "file52.rpgsave",
            b"second",
        );

        let report = activate(&data_root, &instance.id, "second").unwrap();

        assert!(report.backup.is_some());
        assert!(!is_link(&game_saves(&instance)));
        assert_eq!(
            fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
            b"second"
        );
        assert_eq!(
            fs::read(set_saves(&data_root, &instance.id, ORIGINAL_ID).join("file52.rpgsave"))
                .unwrap(),
            b"managed",
            "the old set keeps its files"
        );
    }

    #[test]
    fn detach_converts_the_legacy_junction() {
        let (_tmp, data_root, instance) = setup();
        link_game_to_active_set(&data_root, &instance);

        let report = detach(&data_root, &instance.id).unwrap();

        assert!(report.backup.is_some());
        assert!(!is_link(&game_saves(&instance)));
        assert_eq!(
            fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
            b"managed"
        );
    }

    #[test]
    fn restore_converts_the_legacy_junction() {
        let (_tmp, data_root, instance) = setup();
        link_game_to_active_set(&data_root, &instance);
        let saves = set_saves(&data_root, &instance.id, ORIGINAL_ID);
        let backup_id = backup(&data_root, &instance.id, ORIGINAL_ID)
            .unwrap()
            .backup
            .unwrap();
        write_save(&saves, "file52.rpgsave", b"changed");

        restore_backup(
            &data_root,
            &instance.id,
            ORIGINAL_ID,
            backup_id.file_name().unwrap().to_str().unwrap(),
        )
        .unwrap();

        assert!(!is_link(&game_saves(&instance)));
        assert_eq!(
            fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
            b"managed"
        );
    }

    #[test]
    fn a_link_outside_the_instance_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let (_tmp, data_root, instance) = setup();
        let outside = temp.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        write_save(&outside, "file52.rpgsave", b"not ours");
        fs::remove_dir(game_saves(&instance)).unwrap();
        junction::create(&outside, game_saves(&instance)).unwrap();
        create(&data_root, &instance.id, "second", "Second").unwrap();

        let result = activate(&data_root, &instance.id, "second");

        assert!(matches!(
            result,
            Err(Error::InvalidOperation(
                OperationError::UnexpectedSaveLink { .. }
            ))
        ));
        assert!(is_link(&game_saves(&instance)));
        assert_eq!(
            fs::read(outside.join("file52.rpgsave")).unwrap(),
            b"not ours"
        );
    }
}

#[test]
fn backup_and_restore_round_trip() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "run", "Run").unwrap();
    let saves = set_saves(&data_root, &instance.id, "run");
    write_save(&saves, "file1.rpgsave", b"first");

    let report = backup(&data_root, &instance.id, "run").unwrap();
    assert_eq!(report.files, 1);
    assert!(report.backup.is_some());

    write_save(&saves, "file1.rpgsave", b"changed");
    write_save(&saves, "file2.rpgsave", b"extra");

    let list = backups(&data_root, &instance.id, "run").unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].files, 1);

    let restored = restore_backup(&data_root, &instance.id, "run", &list[0].id).unwrap();
    assert_eq!(restored.files, 1);
    assert!(restored.safety.is_some());
    assert_eq!(fs::read(saves.join("file1.rpgsave")).unwrap(), b"first");
    assert!(!saves.join("file2.rpgsave").exists());

    // Restoring saved a safety copy of the files it replaced.
    assert_eq!(backups(&data_root, &instance.id, "run").unwrap().len(), 2);
}

#[test]
fn backup_of_empty_set_creates_nothing() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "empty", "Empty").unwrap();

    let report = backup(&data_root, &instance.id, "empty").unwrap();

    assert!(report.backup.is_none());
    assert_eq!(report.files, 0);
    assert!(
        backups(&data_root, &instance.id, "empty")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn restoring_unknown_backup_fails() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "run", "Run").unwrap();

    let error = restore_backup(&data_root, &instance.id, "run", "missing").unwrap_err();

    assert!(matches!(error, Error::NotFound { .. }));
}

#[test]
fn restoring_the_active_copy_set_updates_the_game_folder() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "run", "Run").unwrap();
    let saves = set_saves(&data_root, &instance.id, "run");
    write_save(&saves, "file1.rpgsave", b"first");
    activate(&data_root, &instance.id, "run").unwrap();

    backup(&data_root, &instance.id, "run").unwrap();
    write_save(&saves, "file1.rpgsave", b"changed");
    write_save(&game_saves(&instance), "file1.rpgsave", b"changed game");

    let list = backups(&data_root, &instance.id, "run").unwrap();
    restore_backup(&data_root, &instance.id, "run", &list[0].id).unwrap();

    assert_eq!(
        fs::read(game_saves(&instance).join("file1.rpgsave")).unwrap(),
        b"first"
    );
}
