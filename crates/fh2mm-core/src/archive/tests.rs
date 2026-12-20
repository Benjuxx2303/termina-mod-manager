use std::io::Cursor;

use tempfile::TempDir;

use super::extract::{checked_target, entry_is_link, normalized_entry_name};
use super::*;
use crate::error::ArchiveContext;

fn setup() -> (TempDir, PathBuf, String) {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let game_dir = tmp.path().join("game");
    fs::create_dir_all(&data_root).unwrap();
    fs::create_dir_all(&game_dir).unwrap();
    let created = instance::create(&data_root, "Test", &game_dir).unwrap();
    (tmp, data_root, created.id)
}

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}

fn write_7z(path: &Path, entries: &[(&str, &[u8])]) {
    let mut writer = sevenz_rust2::ArchiveWriter::create(path).unwrap();
    for (name, data) in entries {
        writer
            .push_archive_entry(
                ArchiveEntry::new_file(name),
                Some(Cursor::new(data.to_vec())),
            )
            .unwrap();
    }
    writer.finish().unwrap();
}

fn expected_hash(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

fn rar_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn imports_zip_with_wrapper_folder_and_moves_ignored_files() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("BetterSaves.zip");
    write_zip(
        &archive,
        &[
            (
                "BetterSaves/www/js/plugins/BetterSaves.js",
                b"var better = true;",
            ),
            ("BetterSaves/www/data/Config.json", b"{\"ok\":true}"),
            ("BetterSaves/README.md", b"# Better Saves"),
            ("BetterSaves/__MACOSX/._BetterSaves.js", b"junk"),
            ("install.txt", b"copy the folder"),
        ],
    );

    let report = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();
    let installed = &report.installed;

    assert_eq!(installed.id, "bettersaves");
    assert_eq!(installed.name, "BetterSaves");
    assert_eq!(installed.kind, ModKind::Overhaul);
    assert_eq!(report.root, "www");
    assert_eq!(
        installed.ignored_files,
        vec![
            "__MACOSX".to_string(),
            "install.txt".to_string(),
            "README.md".to_string(),
        ]
    );

    let file_paths: Vec<&str> = installed
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(
        file_paths,
        ["www/data/Config.json", "www/js/plugins/BetterSaves.js"]
    );
    let script = installed
        .files
        .iter()
        .find(|file| file.path.ends_with("BetterSaves.js"))
        .unwrap();
    assert_eq!(script.hash, expected_hash(b"var better = true;"));

    let instance = instance::load(&data_root, &instance_id).unwrap();
    let library_dir = paths::game_library_dir(&data_root, &instance.game);
    let mod_dir = paths::mod_dir(&library_dir, "bettersaves");
    assert!(
        paths::mod_files_dir(&mod_dir)
            .join("www/js/plugins/BetterSaves.js")
            .is_file()
    );
    assert!(paths::mod_extra_dir(&mod_dir).join("README.md").is_file());
    assert!(
        paths::mod_extra_dir(&mod_dir)
            .join("__MACOSX/._BetterSaves.js")
            .is_file()
    );
    assert!(paths::mod_extra_dir(&mod_dir).join("install.txt").is_file());
    assert!(
        paths::downloads_dir(&library_dir)
            .join("BetterSaves.zip")
            .is_file()
    );
    assert_eq!(
        crate::modpack::list(&library_dir).unwrap(),
        vec![installed.clone()]
    );
    assert_eq!(
        fs::read_dir(paths::tmp_dir(&library_dir)).unwrap().count(),
        0,
        "the temporary work directory must be removed"
    );
}

#[test]
fn imports_mz_mod_without_content_root_prefix() {
    let tmp = tempfile::tempdir().unwrap();
    let data_root = tmp.path().join("data");
    let game_dir = tmp.path().join("mz-game");
    fs::create_dir_all(&data_root).unwrap();
    fs::create_dir_all(game_dir.join("js")).unwrap();
    fs::write(game_dir.join("js/rmmz_core.js"), b"// mz core").unwrap();
    fs::write(game_dir.join("Game.exe"), b"exe").unwrap();

    let mut definition = crate::game::draft(&game_dir);
    definition.id = "mz-game".to_string();
    definition.write(&data_root).unwrap();
    let instance =
        instance::create_for_game(&data_root, "MZ Test", &game_dir, "mz-game", "Default").unwrap();

    let archive = tmp.path().join("MZMod.zip");
    write_zip(
        &archive,
        &[
            ("MZMod/js/plugins/Foo.js", b"// plugin"),
            ("MZMod/data/Map001.json", b"{}"),
        ],
    );
    let report = import(
        &data_root,
        &instance.id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();

    let file_paths: Vec<&str> = report
        .installed
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(file_paths, ["data/Map001.json", "js/plugins/Foo.js"]);
    assert!(!file_paths.iter().any(|path| path.starts_with("www/")));
}

#[test]
fn adds_www_prefix_when_archive_starts_with_game_dirs() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("NoWww.zip");
    write_zip(
        &archive,
        &[
            ("js/plugins/Foo.js", b"// plugin"),
            ("data/Map001.json", b"{}"),
            ("LICENSE.txt", b"MIT"),
        ],
    );

    let report = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();

    assert_eq!(report.root, "www");
    let file_paths: Vec<&str> = report
        .installed
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(
        file_paths,
        ["www/data/Map001.json", "www/js/plugins/Foo.js"]
    );
    assert_eq!(report.installed.ignored_files, ["LICENSE.txt"]);
}

#[test]
fn rejects_zip_slip_entries() {
    for (index, entry) in [
        "../escaped.txt",
        "/escaped.txt",
        "C:/escaped.txt",
        "www/../../escaped.txt",
    ]
    .into_iter()
    .enumerate()
    {
        let (tmp, data_root, instance_id) = setup();
        let archive = tmp.path().join(format!("Evil{index}.zip"));
        write_zip(&archive, &[(entry, b"gotcha")]);

        let result = import(
            &data_root,
            &instance_id,
            &archive,
            &ImportOptions::default(),
        );

        assert!(
            matches!(result, Err(Error::UnsafeEntry(_))),
            "{entry} should be rejected, got {result:?}"
        );
        let instance = instance::load(&data_root, &instance_id).unwrap();
        let library_dir = paths::game_library_dir(&data_root, &instance.game);
        assert!(!paths::mod_dir(&library_dir, &format!("evil{index}")).exists());
        assert!(!tmp.path().join("escaped.txt").exists());
    }
}

#[test]
fn rejects_zip_entries_with_win32_unsafe_names() {
    for (index, entry) in [
        ".. /escaped.txt",
        "CON",
        "www/a:stream",
        "www/NUL.txt",
        "www/trailing.",
    ]
    .into_iter()
    .enumerate()
    {
        let (tmp, data_root, instance_id) = setup();
        let archive = tmp.path().join(format!("Win32{index}.zip"));
        write_zip(&archive, &[(entry, b"gotcha")]);

        let result = import(
            &data_root,
            &instance_id,
            &archive,
            &ImportOptions::default(),
        );

        assert!(
            matches!(result, Err(Error::UnsafeEntry(_))),
            "{entry} should be rejected, got {result:?}"
        );
        let instance = instance::load(&data_root, &instance_id).unwrap();
        let library_dir = paths::game_library_dir(&data_root, &instance.game);
        assert!(
            !paths::mod_dir(&library_dir, &format!("win32{index}")).exists(),
            "{entry} should not install a mod"
        );
    }
}

#[test]
fn imports_seven_zip_archive() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("SevenMod.7z");
    write_7z(
        &archive,
        &[("SevenMod/www/js/plugins/Seven.js", b"// seven zipper")],
    );

    let report = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();

    assert_eq!(report.installed.id, "sevenmod");
    assert_eq!(report.installed.kind, ModKind::Plugin);
    assert_eq!(report.root, "www");
    assert_eq!(report.installed.files.len(), 1);
    assert_eq!(report.installed.files[0].path, "www/js/plugins/Seven.js");
    assert_eq!(
        report.installed.files[0].hash,
        expected_hash(b"// seven zipper")
    );
}

#[test]
fn imports_rar_archive() {
    let (_tmp, data_root, instance_id) = setup();
    let archive = rar_fixture("RarMod.rar");
    assert!(archive.is_file(), "missing fixture {}", archive.display());

    let report = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();
    let installed = &report.installed;

    assert_eq!(installed.id, "rarmod");
    assert_eq!(installed.name, "RarMod");
    assert_eq!(installed.kind, ModKind::Plugin);
    assert_eq!(report.root, "www");
    assert_eq!(installed.files.len(), 1);
    assert_eq!(installed.files[0].path, "www/js/plugins/TestPlugin.js");
    assert_eq!(installed.files[0].hash, expected_hash(b"// rar plugin"));
    assert_eq!(installed.ignored_files, ["README.md"]);
    assert_eq!(
        installed.source_archive.as_deref(),
        Some("downloads/RarMod.rar")
    );

    let instance = instance::load(&data_root, &instance_id).unwrap();
    let library_dir = paths::game_library_dir(&data_root, &instance.game);
    let mod_dir = paths::mod_dir(&library_dir, "rarmod");
    assert!(
        paths::mod_files_dir(&mod_dir)
            .join("www/js/plugins/TestPlugin.js")
            .is_file()
    );
    assert!(paths::mod_extra_dir(&mod_dir).join("README.md").is_file());
    assert!(
        paths::downloads_dir(&library_dir)
            .join("RarMod.rar")
            .is_file()
    );
    assert_eq!(
        fs::read_dir(paths::tmp_dir(&library_dir)).unwrap().count(),
        0,
        "the temporary work directory must be removed"
    );
}

#[test]
fn rejects_encrypted_rar() {
    let (_tmp, data_root, instance_id) = setup();
    let archive = rar_fixture("EncryptedMod.rar");
    assert!(archive.is_file(), "missing fixture {}", archive.display());

    let result = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    );

    assert!(matches!(
        result,
        Err(Error::Rar {
            context: ArchiveContext::EncryptedRar,
            ..
        })
    ));
}

#[test]
fn rejects_invalid_rar() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("Broken.rar");
    fs::write(&archive, b"not an archive").unwrap();

    let result = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    );

    assert!(matches!(
        result,
        Err(Error::Rar {
            context: ArchiveContext::InvalidRar,
            ..
        })
    ));
}

#[test]
fn rar_entry_names_are_normalized_and_validated() {
    let base = Path::new("extracted");
    assert_eq!(
        normalized_entry_name(Path::new("www\\js\\plugins\\A.js")),
        "www/js/plugins/A.js"
    );

    for unsafe_name in [
        "",
        ".",
        "..\\evil.txt",
        "../evil.txt",
        "/evil.txt",
        "C:\\evil.txt",
        "\\\\server\\share\\evil.txt",
        "www/../../evil.txt",
        "bad\0name.txt",
    ] {
        assert!(
            matches!(
                checked_target(base, unsafe_name),
                Err(Error::UnsafeEntry(_))
            ),
            "accepted unsafe entry {unsafe_name:?}"
        );
    }

    assert_eq!(
        checked_target(base, "www/js/A.js").unwrap(),
        base.join("www/js/A.js")
    );
}

#[test]
fn rar_link_attributes_are_detected() {
    // Windows reparse point, alone and combined with the archive bit.
    assert!(entry_is_link(0x400));
    assert!(entry_is_link(0x420));
    // Unix symbolic link.
    assert!(entry_is_link(0o120_777));
    // Unix regular files, including setgid, and directories.
    assert!(!entry_is_link(0o100_644));
    assert!(!entry_is_link(0o102_755));
    assert!(!entry_is_link(0o040_755));
    // Plain Windows archive attribute.
    assert!(!entry_is_link(0x20));
}

#[test]
fn strips_lone_wrapper_folder_for_flat_plugins() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("FlatMod.zip");
    write_zip(
        &archive,
        &[
            ("FlatMod/Plugin.js", b"// flat"),
            ("README.md", b"# readme"),
        ],
    );

    let report = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();

    assert_eq!(report.installed.files.len(), 1);
    assert_eq!(report.installed.files[0].path, "Plugin.js");
    assert_eq!(report.installed.kind, ModKind::Plugin);
    assert_eq!(report.installed.ignored_files, ["README.md"]);
}

#[test]
fn allows_disabling_the_automatic_prefix() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("NoPrefix.zip");
    write_zip(&archive, &[("js/plugins/Foo.js", b"// plugin")]);

    let options = ImportOptions {
        prefix: Some(String::new()),
        ..Default::default()
    };
    let report = import(&data_root, &instance_id, &archive, &options).unwrap();

    assert_eq!(report.installed.files[0].path, "js/plugins/Foo.js");
    assert_eq!(report.root, "js");
}

#[test]
fn rejects_unsupported_extensions() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("mod.tar");
    fs::write(&archive, b"not an archive").unwrap();

    let result = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    );

    assert!(matches!(result, Err(Error::UnsupportedArchive(_))));
}

#[test]
fn rejects_duplicate_mod_id() {
    let (tmp, data_root, instance_id) = setup();
    let archive = tmp.path().join("Twice.zip");
    write_zip(&archive, &[("www/js/main.js", b"// one")]);
    import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    )
    .unwrap();

    let result = import(
        &data_root,
        &instance_id,
        &archive,
        &ImportOptions::default(),
    );

    assert!(matches!(result, Err(Error::AlreadyExists { .. })));
}
