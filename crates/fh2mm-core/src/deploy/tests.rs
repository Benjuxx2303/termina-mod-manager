//! Tests for the deploy engine. Every test runs on temporary directories and
//! never touches a real game installation.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::*;
use crate::modpack::{Mod, ModFile, ModKind};
use crate::profile::ProfileMod;
use crate::saveset;

fn setup() -> (TempDir, PathBuf, String) {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let game_dir = tmp.path().join("game");
    fs::create_dir_all(&data_root).unwrap();
    fs::create_dir_all(game_dir.join("www/js/plugins")).unwrap();
    fs::write(game_dir.join("www/js/plugins/Foo.js"), b"original foo").unwrap();
    let instance = instance::create(&data_root, "Test", &game_dir).unwrap();
    (tmp, data_root, instance.id)
}

fn game_dir(data_root: &Path, instance_id: &str) -> PathBuf {
    instance::load(data_root, instance_id).unwrap().game_dir
}

/// Shared library of the game used by the instance directory.
fn library_for(instance_dir: &Path) -> PathBuf {
    let data_root = instance_dir.parent().and_then(Path::parent).unwrap();
    let instance_id = instance_dir.file_name().unwrap().to_str().unwrap();
    let instance = instance::load(data_root, instance_id).unwrap();
    paths::game_library_dir(data_root, &instance.game)
}

fn install_mod(instance_dir: &Path, id: &str, files: &[(&str, &[u8])]) -> Mod {
    install_mod_kind(instance_dir, id, ModKind::Unknown, files)
}

fn install_mod_kind(instance_dir: &Path, id: &str, kind: ModKind, files: &[(&str, &[u8])]) -> Mod {
    let mod_dir = paths::mod_dir(&library_for(instance_dir), id);
    let files_dir = paths::mod_files_dir(&mod_dir);
    let mut mod_files = Vec::new();
    for (relative, data) in files {
        let target = paths::safe_join(&files_dir, relative).unwrap();
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, data).unwrap();
        mod_files.push(ModFile {
            path: relative.to_string(),
            hash: blake3::hash(data).to_hex().to_string(),
        });
    }
    let installed = Mod {
        id: id.to_string(),
        name: id.to_string(),
        version: String::new(),
        source_archive: None,
        imported_at: String::new(),
        notes: String::new(),
        kind,
        ignored_files: Vec::new(),
        files: mod_files,
    };
    installed.write_to(&mod_dir).unwrap();
    installed
}

fn set_profile(instance_dir: &Path, id: &str, mods: &[(&str, bool)]) {
    let dir = paths::profile_dir(instance_dir, id);
    paths::ensure_dir(&dir).unwrap();
    let profile = Profile {
        id: id.to_string(),
        name: id.to_string(),
        mods: mods
            .iter()
            .map(|(mod_id, enabled)| ProfileMod {
                id: (*mod_id).to_string(),
                enabled: *enabled,
            })
            .collect(),
        save_set: None,
    };
    profile.write(&dir).unwrap();
}

fn deploy_default(data_root: &Path, instance_id: &str) -> DeployReport {
    deploy(data_root, instance_id, &DeployOptions::default()).unwrap()
}

fn find_action<'a>(report: &'a DeployReport, path: &str) -> &'a Action {
    report
        .actions
        .iter()
        .find(|action| action.path.eq_ignore_ascii_case(path))
        .unwrap_or_else(|| panic!("no action for {path}: {:#?}", report.actions))
}

#[test]
fn deploys_backs_up_originals_and_writes_manifest() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let report = deploy_default(&data_root, &instance_id);

    assert!(!report.dry_run);
    assert_eq!(report.profile, "default");
    assert_eq!(report.actions.len(), 3);
    assert!(report.conflicts.is_empty());
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"mod foo"
    );
    assert_eq!(
        fs::read(game.join("www/js/plugins/New.js")).unwrap(),
        b"new"
    );
    assert_eq!(
        fs::read(paths::backup_dir(&instance_dir).join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
    assert!(
        paths::mod_files_dir(&paths::mod_dir(&library_for(&instance_dir), "alpha"))
            .join("www/js/plugins/Foo.js")
            .is_file(),
        "the mod store must be untouched"
    );

    let foo = find_action(&report, "www/js/plugins/Foo.js");
    assert_eq!(foo.kind, ActionKind::Add);
    assert_eq!(foo.backup.as_deref(), Some("www/js/plugins/Foo.js"));
    assert_eq!(foo.method, Some(Placement::Hardlink));
    let new = find_action(&report, "www/js/plugins/New.js");
    assert_eq!(new.backup, None);

    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    assert_eq!(manifest.profile, "default");
    assert_eq!(manifest.entries.len(), 3);
    let foo_entry = manifest
        .entries
        .iter()
        .find(|entry| entry.path.ends_with("Foo.js"))
        .unwrap();
    assert_eq!(foo_entry.mod_id, "alpha");
    assert_eq!(foo_entry.backup.as_deref(), Some("www/js/plugins/Foo.js"));
    assert_eq!(foo_entry.method, Placement::Hardlink);
    assert!(!paths::pending_file(&instance_dir).exists());
}

#[test]
fn switching_profiles_restores_originals() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    install_mod(&instance_dir, "beta", &[("www/js/plugins/Bar.js", b"bar")]);
    set_profile(&instance_dir, "beta", &[("beta", true)]);
    profile::activate(&data_root, &instance_id, "beta").unwrap();

    let report = deploy_default(&data_root, &instance_id);

    assert_eq!(
        find_action(&report, "www/js/plugins/Foo.js").kind,
        ActionKind::Remove
    );
    assert_eq!(
        find_action(&report, "www/js/plugins/New.js").kind,
        ActionKind::Remove
    );
    assert_eq!(
        find_action(&report, "www/js/plugins/Bar.js").kind,
        ActionKind::Add
    );
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
    assert!(!game.join("www/js/plugins/New.js").exists());
    assert_eq!(
        fs::read(game.join("www/js/plugins/Bar.js")).unwrap(),
        b"bar"
    );
    assert!(
        !paths::backup_dir(&instance_dir)
            .join("www/js/plugins/Foo.js")
            .exists(),
        "the original must be back in the game folder"
    );

    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    assert_eq!(manifest.profile, "beta");
    assert_eq!(manifest.entries.len(), 2);
    let bar = manifest
        .entries
        .iter()
        .find(|entry| entry.path.ends_with("Bar.js"))
        .unwrap();
    assert_eq!(bar.mod_id, "beta");
}

#[test]
fn restore_returns_the_game_to_its_original_state() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    let report = restore(&data_root, &instance_id).unwrap();

    assert!(report.removed.iter().any(|path| path.ends_with("New.js")));
    assert!(report.restored.iter().any(|path| path.ends_with("Foo.js")));
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
    assert!(!game.join("www/js/plugins/New.js").exists());
    assert!(!paths::deployed_file(&instance_dir).exists());
    assert!(!paths::pending_file(&instance_dir).exists());
    assert!(
        paths::mod_files_dir(&paths::mod_dir(&library_for(&instance_dir), "alpha"))
            .join("www/js/plugins/Foo.js")
            .is_file()
    );
}

#[test]
fn restore_plan_matches_restore_and_touches_nothing() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    let plan = restore_plan(&data_root, &instance_id).unwrap();

    assert!(!plan.removed.is_empty());
    assert!(plan.restored.iter().any(|path| path.ends_with("Foo.js")));
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"mod foo"
    );
    assert!(game.join("www/js/plugins/New.js").is_file());

    let report = restore(&data_root, &instance_id).unwrap();
    assert_eq!(report.removed.len(), plan.removed.len());
    assert_eq!(report.restored.len(), plan.restored.len());
}

#[test]
fn restore_plan_without_deployment_is_empty() {
    let (_tmp, data_root, instance_id) = setup();

    let plan = restore_plan(&data_root, &instance_id).unwrap();

    assert!(plan.removed.is_empty());
    assert!(plan.restored.is_empty());
}

#[test]
fn restore_keeps_restored_originals_when_retrying_after_an_interruption() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    // Simulate a restore interrupted after the first entry: the original is
    // back in the game and its backup consumed, yet deployed.json still lists
    // both entries.
    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    let foo = manifest
        .entries
        .iter()
        .find(|entry| entry.path.ends_with("Foo.js"))
        .unwrap();
    let foo_backup = foo.backup.clone().unwrap();
    let backup_path = paths::safe_join(&paths::backup_dir(&instance_dir), &foo_backup).unwrap();
    fs::copy(&backup_path, game.join("www/js/plugins/Foo.js")).unwrap();
    fs::remove_file(&backup_path).unwrap();

    let report = restore(&data_root, &instance_id).unwrap();

    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
    assert!(!game.join("www/js/plugins/New.js").exists());
    assert!(report.warnings.iter().any(|warning| matches!(
        warning,
        Warning::OriginalBackupMissing { path } if path == &foo_backup
    )));
    assert!(!paths::deployed_file(&instance_dir).exists());
}

#[test]
fn restore_progress_persists_only_pending_entries() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);
    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    assert!(manifest.entries.len() > 1);
    let last = manifest.entries.last().unwrap().path.clone();

    save_restore_progress(&instance_dir, &manifest, &manifest.entries[1..]).unwrap();

    let remaining = load_manifest(&instance_dir).unwrap().unwrap();
    assert_eq!(remaining.entries.len(), manifest.entries.len() - 1);
    assert_eq!(remaining.entries.last().unwrap().path, last);

    save_restore_progress(&instance_dir, &manifest, &[]).unwrap();

    assert!(load_manifest(&instance_dir).unwrap().is_none());
}

#[test]
fn restore_plan_skips_entries_with_missing_backup() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);
    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    let foo_backup = manifest
        .entries
        .iter()
        .find(|entry| entry.path.ends_with("Foo.js"))
        .and_then(|entry| entry.backup.clone())
        .unwrap();
    let backup_path = paths::safe_join(&paths::backup_dir(&instance_dir), &foo_backup).unwrap();
    fs::remove_file(&backup_path).unwrap();

    let plan = restore_plan(&data_root, &instance_id).unwrap();

    assert!(!plan.removed.iter().any(|path| path.ends_with("Foo.js")));
    assert!(plan.removed.iter().any(|path| path.ends_with("New.js")));
    assert!(
        plan.warnings
            .iter()
            .any(|warning| matches!(warning, Warning::OriginalBackupMissing { .. }))
    );
}

#[test]
fn deploy_is_idempotent() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);
    let file = paths::deployed_file(&instance_dir);
    let first = fs::read(&file).unwrap();

    let report = deploy_default(&data_root, &instance_id);

    assert!(report.actions.is_empty());
    assert!(report.warnings.is_empty());
    assert_eq!(fs::read(&file).unwrap(), first);
}

#[test]
fn dry_run_touches_nothing() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/New.js", b"new"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let report = deploy(&data_root, &instance_id, &DeployOptions { dry_run: true }).unwrap();

    assert!(report.dry_run);
    assert_eq!(report.actions.len(), 3);
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
    assert!(!game.join("www/js/plugins/New.js").exists());
    assert!(!paths::deployed_file(&instance_dir).exists());
    assert!(!paths::pending_file(&instance_dir).exists());
}

#[test]
fn detects_conflicts_case_insensitively_and_last_mod_wins() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/data/Map.json", b"alpha map")],
    );
    install_mod(&instance_dir, "beta", &[("WWW/DATA/MAP.JSON", b"beta map")]);
    set_profile(&instance_dir, "default", &[("alpha", true), ("beta", true)]);

    let conflicts = conflicts(&data_root, &instance_id).unwrap();

    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].winner, "beta");
    assert_eq!(conflicts[0].losers, ["alpha"]);
    assert!(conflicts[0].path.eq_ignore_ascii_case("www/data/Map.json"));
    assert!(!conflicts[0].managed);

    let report = deploy_default(&data_root, &instance_id);

    assert_eq!(report.conflicts.len(), 1);
    assert_eq!(
        fs::read(game.join("WWW/DATA/MAP.JSON")).unwrap(),
        b"beta map"
    );
    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    assert_eq!(manifest.entries.len(), 1);
    assert_eq!(manifest.entries[0].mod_id, "beta");
}

#[test]
fn updates_paths_that_only_differ_in_case() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/Data/Map.json", b"alpha map")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    install_mod(&instance_dir, "beta", &[("www/data/map.json", b"beta map")]);
    set_profile(&instance_dir, "beta", &[("beta", true)]);
    profile::activate(&data_root, &instance_id, "beta").unwrap();

    let report = deploy_default(&data_root, &instance_id);

    assert_eq!(report.actions.len(), 1);
    assert_eq!(report.actions[0].kind, ActionKind::Update);
    assert_eq!(
        fs::read(game.join("www/data/map.json")).unwrap(),
        b"beta map"
    );
    let manifest = load_manifest(&instance_dir).unwrap().unwrap();
    assert_eq!(manifest.entries.len(), 1);
    assert_eq!(manifest.entries[0].mod_id, "beta");
}

#[test]
fn mod_files_inside_the_save_folder_are_not_deployed() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    fs::create_dir_all(game.join("www/save")).unwrap();
    fs::write(game.join("www/save/file1.rpgsave"), b"player save").unwrap();
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/save/file1.rpgsave", b"save data")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let report = deploy_default(&data_root, &instance_id);

    assert!(report.actions.is_empty());
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| matches!(warning, Warning::SaveFolderSkipped { .. }))
    );
    assert_eq!(
        fs::read(game.join("www/save/file1.rpgsave")).unwrap(),
        b"player save"
    );
    assert!(load_manifest(&instance_dir).unwrap().is_none());
}

#[test]
fn warns_and_repairs_when_a_deployed_file_changed() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    let mut instance = instance::load(&data_root, &instance_id).unwrap();
    instance.deploy_method = DeployMethod::Copy;
    instance::save(&data_root, &instance).unwrap();
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);
    fs::write(game.join("www/js/plugins/Foo.js"), b"tampered").unwrap();

    let report = deploy_default(&data_root, &instance_id);

    assert!(
        report
            .warnings
            .iter()
            .any(|warning| matches!(warning, Warning::DeployedFileChanged { .. }))
    );
    assert_eq!(report.actions.len(), 1);
    assert_eq!(report.actions[0].kind, ActionKind::Update);
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"mod foo"
    );
}

#[test]
fn deploy_refuses_orphan_pending_and_repair_recovers() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"alpha foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);
    let previous = load_manifest(&instance_dir).unwrap().unwrap().entries;

    // Simulate a crash while replacing alpha with beta: the new file was
    // placed but deployed.json was never updated.
    install_mod(
        &instance_dir,
        "beta",
        &[("www/js/plugins/Foo.js", b"beta foo")],
    );
    fs::write(game.join("www/js/plugins/Foo.js"), b"beta foo").unwrap();
    let pending = Pending {
        version: MANIFEST_VERSION,
        profile: "default".to_string(),
        started_at: "2026-12-02T20:00:00-03:00".to_string(),
        previous,
        target: vec![PendingTarget {
            path: "www/js/plugins/Foo.js".to_string(),
            mod_id: "beta".to_string(),
            hash: blake3::hash(b"beta foo").to_hex().to_string(),
            backup: Some("www/js/plugins/Foo.js".to_string()),
        }],
    };
    write_pending(&instance_dir, &pending).unwrap();

    let result = deploy(&data_root, &instance_id, &DeployOptions::default());
    assert!(matches!(result, Err(Error::PendingDeployment)));

    let report = repair(&data_root, &instance_id).unwrap();

    assert!(report.had_pending);
    assert!(report.removed.iter().any(|path| path.ends_with("Foo.js")));
    assert!(report.restored.iter().any(|path| path.ends_with("Foo.js")));
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
    assert!(!paths::deployed_file(&instance_dir).exists());
    assert!(!paths::pending_file(&instance_dir).exists());

    set_profile(&instance_dir, "default", &[("beta", true)]);
    let report = deploy_default(&data_root, &instance_id);
    assert!(!report.actions.is_empty());
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"beta foo"
    );
}

#[test]
fn repair_without_pending_reports_drift_only() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    let report = repair(&data_root, &instance_id).unwrap();

    assert!(!report.had_pending);
    assert!(report.removed.is_empty());
    assert!(report.restored.is_empty());
    assert!(paths::deployed_file(&instance_dir).exists());
}

#[test]
fn status_reports_profile_deployment_and_conflicts() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    install_mod(
        &instance_dir,
        "beta",
        &[("www/js/plugins/Foo.js", b"beta foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true), ("beta", true)]);
    deploy_default(&data_root, &instance_id);

    let status = status(&data_root, &instance_id).unwrap();

    assert_eq!(status.profile, "default");
    assert!(!status.pending);
    assert_eq!(status.deployed.as_ref().unwrap().entries, 2);
    assert_eq!(status.deployed.as_ref().unwrap().profile, "default");
    assert_eq!(status.conflicts.len(), 1);
    assert!(status.warnings.is_empty());
}

fn plugin_names(game: &Path) -> Vec<String> {
    let text = fs::read_to_string(game.join("www/js/plugins.js")).unwrap();
    let open = text.find('[').unwrap();
    let close = text.rfind(']').unwrap();
    let entries: Vec<serde_json::Value> = serde_json::from_str(&text[open..=close]).unwrap();
    entries
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn plugin_mods_register_entries_and_restore_the_original() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    let original = "// header\nvar $plugins =\n[\n{\"name\":\"Original\",\"status\":true,\"description\":\"\",\"parameters\":{}}\n];\n";
    fs::write(game.join("www/js/plugins.js"), original).unwrap();
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Alpha.js", b"// alpha")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let report = deploy_default(&data_root, &instance_id);

    assert_eq!(plugin_names(&game), ["Original", "Alpha"]);
    let entry = find_action(&report, "www/js/plugins.js");
    assert_eq!(entry.mod_id, "fh2mm-adapter");
    assert_eq!(entry.method, Some(Placement::Copy));
    assert_eq!(entry.backup.as_deref(), Some("www/js/plugins.js"));
    assert!(paths::adapters_file(&instance_dir).is_file());

    set_profile(&instance_dir, "default", &[]);
    deploy_default(&data_root, &instance_id);

    assert_eq!(
        fs::read_to_string(game.join("www/js/plugins.js")).unwrap(),
        original
    );
    assert!(!paths::adapters_file(&instance_dir).exists());
}

#[test]
fn mod_plugins_js_is_merged_instead_of_replacing_the_file() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    let original = "// header\nvar $plugins =\n[\n{\"name\":\"Original\",\"status\":true,\"description\":\"\",\"parameters\":{}}\n];\n";
    fs::write(game.join("www/js/plugins.js"), original).unwrap();
    let mod_plugins = r#"var $plugins = [{"name":"Alpha","status":true,"description":"from mod","parameters":{"speed":"2"}}];"#;
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Alpha.js", b"// alpha"),
            ("www/js/plugins.js", mod_plugins.as_bytes()),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let report = deploy_default(&data_root, &instance_id);

    assert!(report.conflicts.is_empty());
    assert_eq!(plugin_names(&game), ["Original", "Alpha"]);
    let text = fs::read_to_string(game.join("www/js/plugins.js")).unwrap();
    assert!(text.contains("from mod"));
    assert!(text.contains("\"speed\""));
}

#[test]
fn flat_plugin_mods_are_deployed_into_js_plugins() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod_kind(
        &instance_dir,
        "flat",
        ModKind::Plugin,
        &[("Flat.js", b"// flat")],
    );
    set_profile(&instance_dir, "default", &[("flat", true)]);

    deploy_default(&data_root, &instance_id);

    assert!(game.join("www/js/plugins/Flat.js").is_file());
    assert!(!game.join("Flat.js").exists());
    assert_eq!(plugin_names(&game), ["Flat"]);
}

#[test]
fn disabled_plugin_mods_are_not_registered() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Alpha.js", b"// alpha")],
    );
    set_profile(&instance_dir, "default", &[("alpha", false)]);

    let report = deploy_default(&data_root, &instance_id);

    assert!(report.actions.is_empty());
    assert!(!game.join("www/js/plugins.js").exists());
    assert!(!game.join("www/js/plugins/Alpha.js").exists());
}

/// Regression for the v1 bug: restoring the original game must leave the
/// active save set and its contents untouched.
#[test]
fn restoring_the_game_does_not_touch_the_active_save_set() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);

    saveset::adopt(&data_root, &instance_id, "Original").unwrap();
    let active_before = instance::load(&data_root, &instance_id)
        .unwrap()
        .active_save_set
        .unwrap();
    let active_saves = saveset::saves_dir(&data_root, &instance_id, &active_before).unwrap();
    fs::write(active_saves.join("file52.rpgsave"), b"played after deploy").unwrap();
    fs::write(game.join("www/save/file53.rpgsave"), b"played in game").unwrap();

    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"mod foo"
    );

    restore(&data_root, &instance_id).unwrap();

    assert_eq!(
        instance::load(&data_root, &instance_id)
            .unwrap()
            .active_save_set
            .as_deref(),
        Some(active_before.as_str())
    );
    assert_eq!(
        fs::read(active_saves.join("file52.rpgsave")).unwrap(),
        b"played after deploy"
    );
    assert_eq!(
        fs::read(game.join("www/save/file53.rpgsave")).unwrap(),
        b"played in game"
    );
}

#[test]
fn hardlinked_destination_aborts_before_backup() {
    let (tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let foreign = tmp.path().join("foreign.js");
    fs::write(&foreign, b"foreign foo").unwrap();
    let dest = game.join("www/js/plugins/Foo.js");
    fs::remove_file(&dest).unwrap();
    fs::hard_link(&foreign, &dest).unwrap();

    let result = deploy(&data_root, &instance_id, &DeployOptions::default());

    assert!(matches!(
        result,
        Err(Error::InvalidOperation(
            OperationError::GameFileHardlinked { .. }
        ))
    ));
    assert_eq!(fs::read(&dest).unwrap(), b"foreign foo");
    assert!(
        !paths::backup_dir(&instance_dir)
            .join("www/js/plugins/Foo.js")
            .exists()
    );
    assert!(!paths::pending_file(&instance_dir).exists());
    assert!(!paths::deployed_file(&instance_dir).exists());
}

#[test]
fn content_equal_destinations_abort_before_backup() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    let mut instance = instance::load(&data_root, &instance_id).unwrap();
    instance.deploy_method = DeployMethod::Copy;
    instance::save(&data_root, &instance).unwrap();

    fs::write(game.join("www/js/plugins/Foo.js"), b"mod foo").unwrap();
    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"mod foo")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let result = deploy(&data_root, &instance_id, &DeployOptions::default());

    assert!(matches!(
        result,
        Err(Error::InvalidOperation(
            OperationError::GameFilesAlreadyModded { .. }
        ))
    ));
    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"mod foo"
    );
    assert!(
        !paths::backup_dir(&instance_dir)
            .join("www/js/plugins/Foo.js")
            .exists()
    );
    assert!(!paths::pending_file(&instance_dir).exists());
    assert!(!paths::deployed_file(&instance_dir).exists());
}

#[test]
fn partial_equality_does_not_trigger_the_guard() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    let mut instance = instance::load(&data_root, &instance_id).unwrap();
    instance.deploy_method = DeployMethod::Copy;
    instance::save(&data_root, &instance).unwrap();

    fs::write(game.join("www/js/plugins/Foo.js"), b"mod foo").unwrap();
    fs::write(game.join("www/js/plugins/Bar.js"), b"original bar").unwrap();
    install_mod(
        &instance_dir,
        "alpha",
        &[
            ("www/js/plugins/Foo.js", b"mod foo"),
            ("www/js/plugins/Bar.js", b"mod bar"),
        ],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);

    let report = deploy_default(&data_root, &instance_id);

    assert_eq!(
        find_action(&report, "www/js/plugins/Foo.js").kind,
        ActionKind::Add
    );
    assert_eq!(
        find_action(&report, "www/js/plugins/Bar.js").kind,
        ActionKind::Add
    );
    assert_eq!(
        fs::read(game.join("www/js/plugins/Bar.js")).unwrap(),
        b"mod bar"
    );
    assert_eq!(
        fs::read(paths::backup_dir(&instance_dir).join("www/js/plugins/Bar.js")).unwrap(),
        b"original bar"
    );
}

#[test]
fn managed_update_is_not_blocked_by_the_guard() {
    let (_tmp, data_root, instance_id) = setup();
    let instance_dir = paths::instance_dir(&data_root, &instance_id);
    let game = game_dir(&data_root, &instance_id);
    let mut instance = instance::load(&data_root, &instance_id).unwrap();
    instance.deploy_method = DeployMethod::Copy;
    instance::save(&data_root, &instance).unwrap();

    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"alpha v1")],
    );
    set_profile(&instance_dir, "default", &[("alpha", true)]);
    deploy_default(&data_root, &instance_id);

    install_mod(
        &instance_dir,
        "alpha",
        &[("www/js/plugins/Foo.js", b"alpha v2")],
    );

    deploy_default(&data_root, &instance_id);

    assert_eq!(
        fs::read(game.join("www/js/plugins/Foo.js")).unwrap(),
        b"alpha v2"
    );
    assert_eq!(
        fs::read(paths::backup_dir(&instance_dir).join("www/js/plugins/Foo.js")).unwrap(),
        b"original foo"
    );
}
