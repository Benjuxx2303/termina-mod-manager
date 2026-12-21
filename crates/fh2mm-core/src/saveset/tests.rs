//! Tests for save sets. Every test runs on temporary directories and never
//! touches a real game installation.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::backup::{set_backup_dir, set_backups_dir};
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

fn journal_file(data_root: &Path, instance_id: &str) -> PathBuf {
    paths::savesets_dir(&paths::instance_dir(data_root, instance_id)).join(".switch.json")
}

fn write_test_journal(
    data_root: &Path,
    instance_id: &str,
    to: &str,
    sync_into: Option<&str>,
    phase: u8,
) {
    let journal = SwitchJournal {
        version: JOURNAL_VERSION,
        to: to.to_string(),
        sync_into: sync_into.map(str::to_string),
        phase,
    };
    write_journal(data_root, instance_id, &journal).unwrap();
}

fn hidden_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with('.'))
        .collect();
    names.sort();
    names
}

#[test]
fn recovering_a_pending_switch_in_sync_phase_completes_it() {
    let (_tmp, data_root, instance) = setup();
    adopt(&data_root, &instance.id, "Original").unwrap();
    write_save(&game_saves(&instance), "file52.rpgsave", b"played again");
    create(&data_root, &instance.id, "second", "Second").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, "second"),
        "file52.rpgsave",
        b"second save",
    );
    write_test_journal(
        &data_root,
        &instance.id,
        "second",
        Some(ORIGINAL_ID),
        PHASE_SYNC,
    );

    recover_switch(&data_root, &instance.id).unwrap();

    assert_eq!(
        fs::read(set_saves(&data_root, &instance.id, ORIGINAL_ID).join("file52.rpgsave")).unwrap(),
        b"played again"
    );
    assert_eq!(
        fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
        b"second save"
    );
    assert_eq!(
        instance::load(&data_root, &instance.id)
            .unwrap()
            .active_save_set
            .as_deref(),
        Some("second")
    );
    assert!(!journal_file(&data_root, &instance.id).exists());
}

#[test]
fn recovering_a_pending_switch_in_swap_phase_finishes_without_merging() {
    let (_tmp, data_root, instance) = setup();
    adopt(&data_root, &instance.id, "Original").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, ORIGINAL_ID),
        "file52.rpgsave",
        b"original",
    );
    write_save(&game_saves(&instance), "file52.rpgsave", b"old game");
    create(&data_root, &instance.id, "second", "Second").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, "second"),
        "file52.rpgsave",
        b"second save",
    );
    write_test_journal(&data_root, &instance.id, "second", None, PHASE_SWAP);
    // Simulate dying between the two renames of the game folder swap.
    let game = game_saves(&instance);
    let parent = game.parent().unwrap().to_path_buf();
    fs::rename(&game, parent.join(".save.old-1-0")).unwrap();

    recover_switch(&data_root, &instance.id).unwrap();

    assert_eq!(
        fs::read(game_saves(&instance).join("file52.rpgsave")).unwrap(),
        b"second save"
    );
    assert_eq!(
        fs::read(set_saves(&data_root, &instance.id, ORIGINAL_ID).join("file52.rpgsave")).unwrap(),
        b"original"
    );
    assert_eq!(
        instance::load(&data_root, &instance.id)
            .unwrap()
            .active_save_set
            .as_deref(),
        Some("second")
    );
    assert!(!journal_file(&data_root, &instance.id).exists());
    assert!(hidden_entries(&parent).is_empty());
}

#[test]
fn recovering_after_restoring_the_set_syncs_the_game_folder() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "run", "Run").unwrap();
    let saves = set_saves(&data_root, &instance.id, "run");
    write_save(&saves, "file1.rpgsave", b"first");
    activate(&data_root, &instance.id, "run").unwrap();
    write_save(&game_saves(&instance), "file1.rpgsave", b"unsaved progress");
    let backup_report = backup(&data_root, &instance.id, "run").unwrap();
    let backup_id = backup_report
        .backup
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // Simulate a restore interrupted after replacing the set but before
    // syncing the game folder.
    let source = set_backup_dir(&data_root, &instance.id, "run", &backup_id).unwrap();
    replace_dir(&saves, |staging| copy_dir_contents(&source, staging)).unwrap();
    write_test_journal(&data_root, &instance.id, "run", None, PHASE_SWAP);

    restore_backup(&data_root, &instance.id, "run", &backup_id).unwrap();

    assert_eq!(fs::read(saves.join("file1.rpgsave")).unwrap(), b"first");
    assert_eq!(
        fs::read(game_saves(&instance).join("file1.rpgsave")).unwrap(),
        b"first"
    );
    assert!(!journal_file(&data_root, &instance.id).exists());
}

#[test]
fn backups_ignore_hidden_partial_folders() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "run", "Run").unwrap();
    let saves = set_saves(&data_root, &instance.id, "run");
    write_save(&saves, "file1.rpgsave", b"first");
    backup(&data_root, &instance.id, "run").unwrap();

    let backups_dir = set_backups_dir(&data_root, &instance.id, "run");
    let partial = backups_dir.join(".partial-saves-29990101_0000");
    write_save(&partial, "file1.rpgsave", b"partial");

    let list = backups(&data_root, &instance.id, "run").unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].id.starts_with('.'));
    let result = restore_backup(
        &data_root,
        &instance.id,
        "run",
        ".partial-saves-29990101_0000",
    );
    assert!(matches!(result, Err(Error::NotFound { .. })));
}

#[test]
fn save_operations_leave_no_hidden_siblings() {
    let (_tmp, data_root, instance) = setup();
    write_save(&game_saves(&instance), "file1.rpgsave", b"first");
    adopt(&data_root, &instance.id, "Original").unwrap();
    create(&data_root, &instance.id, "second", "Second").unwrap();
    write_save(
        &set_saves(&data_root, &instance.id, "second"),
        "file1.rpgsave",
        b"second",
    );
    activate(&data_root, &instance.id, "second").unwrap();
    detach(&data_root, &instance.id).unwrap();

    let parent = game_saves(&instance).parent().unwrap().to_path_buf();
    assert!(hidden_entries(&parent).is_empty());
    assert!(hidden_entries(&set_dir(&data_root, &instance.id, ORIGINAL_ID)).is_empty());
    assert!(!journal_file(&data_root, &instance.id).exists());
    assert_eq!(
        fs::read(game_saves(&instance).join("file1.rpgsave")).unwrap(),
        b"second"
    );
}

#[test]
fn usage_reports_owner_active_state_and_linked_profiles() {
    let (_tmp, data_root, instance) = setup();
    create(&data_root, &instance.id, "first", "First").unwrap();
    create(&data_root, &instance.id, "second", "Second").unwrap();
    activate(&data_root, &instance.id, "first").unwrap();
    crate::profile::create(&data_root, &instance.id, "other", "Other").unwrap();
    crate::profile::set_save_set(&data_root, &instance.id, "other", Some("first")).unwrap();

    let used = usage(&data_root, &instance.id, "first").unwrap();

    assert_eq!(used.instance_id, instance.id);
    assert_eq!(used.instance_name, instance.name);
    assert!(used.active_in_game);
    assert!(!used.follow_profile_mode);
    assert_eq!(
        used.profiles,
        vec![LinkedProfile {
            id: "other".to_string(),
            name: "Other".to_string(),
        }]
    );

    let unused = usage(&data_root, &instance.id, "second").unwrap();
    assert!(!unused.active_in_game);
    assert!(unused.profiles.is_empty());

    let mut updated = instance::load(&data_root, &instance.id).unwrap();
    updated.profile_switch_saves = ProfileSwitchSaves::FollowProfile;
    instance::save(&data_root, &updated).unwrap();
    assert!(
        usage(&data_root, &instance.id, "first")
            .unwrap()
            .follow_profile_mode
    );
}

#[test]
fn resync_active_to_game_after_moving_the_game_folder() {
    let (tmp, data_root, instance) = setup();
    write_save(&game_saves(&instance), "old.rpgsave", b"original");
    adopt(&data_root, &instance.id, "Original").unwrap();

    let new_game = tmp.path().join("moved-game");
    let new_saves = new_game.join("www/save");
    fs::create_dir_all(&new_saves).unwrap();
    write_save(&new_saves, "stale.rpgsave", b"stale");

    let updated = instance::set_game_dir(&data_root, &instance.id, &new_game).unwrap();

    assert_eq!(updated.game_dir, new_game);
    assert_eq!(
        fs::read(new_saves.join("old.rpgsave")).unwrap(),
        b"original"
    );
    assert!(!new_saves.join("stale.rpgsave").exists());
    let backups = paths::backup_dir(&paths::instance_dir(&data_root, &instance.id));
    let backed_up = fs::read_dir(&backups)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .any(|entry| entry.path().join("stale.rpgsave").is_file());
    assert!(
        backed_up,
        "stale saves in the new folder are backed up first"
    );
    assert_eq!(
        fs::read(game_saves(&instance).join("old.rpgsave")).unwrap(),
        b"original",
        "the old game folder is not touched"
    );
}
