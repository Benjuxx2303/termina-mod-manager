# Games and launching

Everything specific to a game lives in its definition (`games/<id>.toml`). The
Fear & Hunger 2 definition is embedded; the user can add more in
`<data>/games/`. Fields are documented in [File formats](file-formats.md).

## Adding a game

The GUI's "Add game" wizard picks the folder, detects the engine and generates
an editable draft definition:

- RPG Maker MV if `www/js/rpg_core.js` exists.
- RPG Maker MZ if `js/rmmz_core.js` exists at the root.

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
