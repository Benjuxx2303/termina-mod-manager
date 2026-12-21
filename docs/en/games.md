# Games and launching

Everything specific to a game lives in its definition (`games/<id>.toml`). The
Fear & Hunger 2 definition is embedded; the user can add more in
`<data>/games/`. Fields are documented in [File formats](file-formats.md).

## Adding a game

The GUI's "Add game" wizard picks the folder, detects the engine and generates
an editable draft definition:

- RPG Maker MV if `www/js/rpg_core.js` or `js/rpg_core.js` exists.
- RPG Maker MZ if `js/rmmz_core.js` exists at the root.
- Legacy engines, detected from their scripts/data files or RGSS libraries:
  RPG Maker 2000/2003 (`RPG_RT.exe` + `RPG_RT.ldb`), XP (`.rxdata`/`.rgssad`/
  `RGSS1*`), VX (`.rvdata`/`.rgss2a`/`RGSS2*`) and VX Ace (`.rvdata2`/`.rgss3a`/
  `RGSS3*`). They are informational; only MV and MZ generate the default
  managed files and content root.

Settings shows the engine detected in the current game folder of the instance.

A game without Steam has no `steam_app_id`. The same engine does not imply mod
compatibility: encrypted assets or different structures may not work with
overhauls.

## Launching

- **Through Steam**: `steam://rungameid/<appid>`; keeps Steam Input and
  playtime.
- **Direct** (Windows only): runs the `exe` with `launch_args` and `game_dir` as
  the working directory.
- On Linux only the Steam launch is offered; `launch --exe` is rejected because
  an `.exe` needs Proton.
- Both deploy the active profile first if "deploy before launching" is enabled
  (the default), and both are blocked if the game is already running.

## Game folder

The instance's game folder can be opened in the system file manager from the
header's "More options" menu or from Settings. If the folder no longer exists,
the GUI reports `error.invalid_game_dir`.

## Editing an instance

Settings lets you edit the active instance: change its game folder, its
identifier (its data directory `instances/<id>/` is renamed and
`active_instance`/`instance_order` in `config.toml` are updated), set a
per-instance Steam AppID override, and reorder the instances in the selector
with «Move up»/«Move down» (the active instance is the one selected when the program starts).

Changing the game folder is refused while the game is running, while a
deployment is pending, or while `deployed.json` still exists (restore first).
If a save set is active, it is copied into the new game folder after backing up
any saves already there; the old folder is not modified. Location and id
changes ask for confirmation; the CLI has `instance edit` and `instance order`.

## Steam metadata

When adding an instance, the game's Steam AppID and display name are looked up
in the local Steam manifests (`libraryfolders.vdf` and `appmanifest_*.acf`),
offline and without calling any web API:

- By folder: the installation folder is compared with each manifest's
  `steamapps/common/<installdir>`.
- By name: the game name is compared (case-insensitively) with the manifest
  `name` or the install folder name; this fills the AppID.
- By AppID: the manifest with that ID fills the game name.

The wizard's "Detect from Steam" button uses the AppID when present and the
name otherwise; "Detect engine" and instance creation also fill the AppID when
the game is installed through Steam. Games not installed through Steam keep the
AppID field manual.
