//! Smoke tests for the command-line interface.
//!
//! Every test runs the real binary against an isolated data directory
//! (`APPDATA` on Windows, `XDG_DATA_HOME` on Unix) and a temporary game
//! folder, so the user data directory is never touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Temporary directory removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let suffix = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("fh2mm-cli-test-{}-{suffix}", std::process::id()));
        fs::create_dir_all(&path).expect("create temporary directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Environment {
    _root: TempDir,
    appdata: PathBuf,
    game_dir: PathBuf,
}

impl Environment {
    fn new() -> Self {
        let root = TempDir::new();
        let appdata = root.path().join("appdata");
        let game_dir = root.path().join("game");
        fs::create_dir_all(&appdata).expect("create appdata");
        fs::create_dir_all(game_dir.join("www/js")).expect("create game folder");
        fs::write(game_dir.join("www/js/rpg_core.js"), b"// test").expect("write game file");
        Self {
            _root: root,
            appdata,
            game_dir,
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fh2mm"))
            .env("APPDATA", &self.appdata)
            .env("XDG_DATA_HOME", &self.appdata)
            .env("RUST_LOG", "off")
            .args(args)
            .output()
            .expect("run the CLI")
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

#[test]
fn help_lists_the_main_commands() {
    let env = Environment::new();
    let output = env.run(&["--help"]);

    assert!(output.status.success());
    let text = stdout(&output);
    for command in [
        "instance", "profile", "saveset", "mod", "deploy", "launch", "update",
    ] {
        assert!(text.contains(command), "help should list {command}: {text}");
    }
}

#[test]
fn update_help_documents_the_check_flag() {
    let env = Environment::new();
    let output = env.run(&["update", "--help"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("--check"));
}

#[test]
fn lang_check_reports_no_missing_keys() {
    let env = Environment::new();
    let output = env.run(&["lang", "check", "es"]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout(&output).contains("es"));
}

#[test]
fn instance_add_list_and_delete() {
    let env = Environment::new();
    let game = env.game_dir.display().to_string();

    let added = env.run(&["instance", "add", "--name", "Test", "--game-dir", &game]);
    assert!(
        added.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&added.stderr)
    );

    let listed = env.run(&["instance", "list"]);
    assert!(listed.status.success());
    assert!(stdout(&listed).contains("test"));

    let deleted = env.run(&["instance", "delete", "test", "--yes"]);
    assert!(
        deleted.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&deleted.stderr)
    );

    let listed = env.run(&["instance", "list"]);
    assert!(listed.status.success());
    assert!(!stdout(&listed).contains(" test "));
}

#[test]
fn profile_create_and_list() {
    let env = Environment::new();
    let game = env.game_dir.display().to_string();

    let added = env.run(&["instance", "add", "--name", "Test", "--game-dir", &game]);
    assert!(added.status.success());

    let created = env.run(&["profile", "create", "second", "--name", "Segundo"]);
    assert!(
        created.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&created.stderr)
    );

    let listed = env.run(&["profile", "list"]);
    assert!(listed.status.success());
    let text = stdout(&listed);
    assert!(text.contains("second"), "{text}");
    assert!(text.contains("Segundo"), "{text}");
}
