# Deployment and restoration

Goal: bring `game_dir` to the state of the active profile.

## Plan and execution

1. **Checks**: `game_dir` exists, the game is not running, and there is no
   orphan `pending.json` (if there is one, `repair` is required).
2. **Desired state**: walk the enabled mods in order and build
   `path -> (mod, file)`. The last one wins; conflicts are recorded.
3. **Current state**: read `deployed.json` and verify that the deployed files
   are still intact.
4. **Plan**: compute what to remove, add and update. Before writing
   `pending.json`, the plan is rejected if a destination that would be backed
   up has more than one hardlink, or if every existing file destination
   already matches the mods: this avoids saving files from another deployment
   as originals.
5. **Remove**: delete what no longer belongs and restore its original from
   `state/backup/`.
6. **Add/update**: move every unrecorded original destination to the backup;
   create a hardlink to the library and, if that fails (another disk or
   permissions), copy instead.
7. **Finish**: write `deployed.json` atomically, delete `pending.json` and
   return a report.

## Guarantees

- `--dry-run` shows the plan without touching anything; it also rejects an
  unsafe plan.
- The operation is idempotent.
- If the game folder looks like it was deployed by another copy of the
  manager, `deploy` aborts before creating backups and asks you to verify the
  files in Steam.
- `restore` removes everything deployed and puts the originals back: the game
  is left as Steam installed it. It is resumable: after each entry the
  remaining ones are rewritten to `deployed.json`. If an entry has no backup
  (for example because an interrupted earlier restore already put it back),
  the game file is left untouched and a warning asks to verify the game files
  in Steam.
- Hardlinks are never used inside the save folder.
- Nothing outside `deployed.json` and the backup is touched, except for moving
  originals.
- If Steam changes original files, this is detected by comparing against the
  backup and reported.
- `deploy`, `restore`, `repair` and profile switching **do not touch saves**.

## Safety and robustness

- Every resulting path is validated inside `game_dir`, the instance directory
  or the game library.
- Paths with `..`, absolute paths or drive letters are rejected when
  extracting archives; so are names Win32 would reinterpret (`:`, control
  characters, trailing dots or spaces, reserved devices such as `CON`/`NUL`).
  The same validation runs on every `safe_join` and on `mod.toml` paths when a
  mod is loaded.
- In the GUI, destructive actions and the header menu are disabled while a
  background job is running, queued imports wait for open dialogs, and actions
  applied while a job is active show `activity.busy` instead of mutating the
  same state as the worker.
- Nothing is ever deleted outside the instance directory, `games/<game_id>/`
  or what is listed in `deployed.json`.
- Destructive actions follow this pattern: the core computes a plan, the
  interface asks for confirmation (default **Cancel**) and only then is the
  action executed. In the CLI, confirmation is `y/N` and can be skipped with
  `--yes`.
- Tests use `tempfile` and never the real game folder.

## Migrations

Migrations are one-way, make a full backup before starting and record what
they did.

| Migration | What changes | Backup |
|---|---|---|
| v1 → v2 | Per-profile saves → independent save sets | `state/backup/migration-v2-<date>/` |
| v2 → v3 | Per-instance mods → game library | `state/backup/migration-v3-<date>/` |

In v2→v3, if two instances bring different mods with the same id, the second
one is renamed (`<id>-<instance>`) and its profile references are fixed.
`config.toml` and `instance.toml` are at `schema = 3`.
