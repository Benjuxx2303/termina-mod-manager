# Architecture

## Workspace

Cargo workspace:

```
fh2mm/
  Cargo.toml                # [workspace]
  crates/
    fh2mm-core/             # logic, no UI or prints
    fh2mm-cli/              # fh2mm.exe binary
    fh2mm-gui/              # fh2mm-gui.exe binary
  assets/
    games/                  # embedded definitions (include_str!)
    lang/                   # embedded language catalogs (include_str!)
  docs/
```

Core modules: `paths`, `config`, `game`, `instance`, `modpack`, `profile`,
`archive`, `deploy`, `adapters`, `saveset`, `snapshot`, `steam`, `launch`,
`i18n`, `logging`, `migrate`, `transfer`, `clock`, `toml_io` and `error`.

## Principles

- The core does not print, does not prompt and contains no human-facing text:
  it returns types and typed errors (`thiserror`).
- The CLI and the GUI are thin layers.
- No `unwrap()` or `expect()` outside tests.
- Every test uses temporary directories (`tempfile`); a real installation is
  never touched.

## Data layout

Data directory: `%APPDATA%\fh2mm\` on Windows, `$XDG_DATA_HOME/fh2mm` (or
`~/.local/share/fh2mm`) on Linux, or `data/` in portable mode.

```
fh2mm\
  config.toml                 # schema = 3
  lang\<code>.toml            # languages added by the user
  logs\fh2mm.log
  games\
    <game_id>.toml            # user-provided definitions
    <game_id>\
      downloads\              # imported original archives
      mods\<mod_id>\
        mod.toml
        files\                # files with paths relative to game_dir
        extra\                # files that do not belong to the game
      tmp\                    # temporary extraction
  instances\<instance_id>\
    instance.toml             # schema = 3
    profiles\<profile_id>\
      profile.toml
      snapshots\              # saved copies of the profile
    savesets\<ss_id>\
      saveset.toml
      saves\                  # saves of the set
      backups\<date>\         # dated backups
    state\
      deployed.json           # what is currently deployed
      pending.json            # plan in progress
      adapters.json           # state of the plugins.js adapter
      backup\                 # replaced originals
      backup\migration-vN-<date>\
```

Identifiers (`id`) are slugs: lowercase letters, digits and hyphens. In the
GUI, profiles are created by name only; the id is derived automatically.

The schemas are documented in [File formats](file-formats.md).

Portable data (`transfer`): `data export` writes a ZIP with definitions, mods,
instances/profiles and save sets (marker `fh2mm-data.toml`, format 1) and
`data import` accepts that ZIP or a portable folder (`data/` or its parent),
validates every path, backs up affected data to `state/backup/import-<stamp>/`
and writes `report.toml` there.
