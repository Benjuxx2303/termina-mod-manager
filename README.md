# Termina Mod Manager

[Español](README.es.md) | English

Mod manager for **Fear & Hunger 2: Termina** (Steam). It installs mods into a
per-game library, creates profiles with their own mod list, manages save sets,
deploys mods to the game folder, restores the originals, and launches the game
through Steam.

There are two executables (with the `.exe` extension on Windows):

- `fh2mm` — command-line interface.
- `fh2mm-gui` — graphical interface with drag and drop.

It runs on Windows 10/11 and on Linux x64 with the game installed through Steam
and run with Proton.

## Quick start (CLI)

On first use, register the game installation. The folder is detected from
Steam; if it does not show up, pass it with `--game-dir`.

```
fh2mm instance add --name "Termina"
```

Import mods (`.zip`, `.7z` or `.rar`) and manage them in the active profile:

```
fh2mm mod import C:\path\BetterSaves.zip
fh2mm mod list
fh2mm profile add-mod better-saves
fh2mm profile mods
```

Mods are stored in the game library (`games\<game>\mods\`): every instance of
the same game shares them, and different games never mix. Deleting a mod
removes it from the library and from the profiles of every instance of that
game.

Deploy the active profile and launch the game:

```
fh2mm deploy            # copy the mods into the game folder
fh2mm launch            # deploy and launch the game through Steam
fh2mm status            # what is currently deployed
fh2mm restore           # remove the mods and leave the game as it was
```

If a deployment is interrupted, `fh2mm repair` makes the game folder consistent
again.

### Profiles and saves

Each profile keeps its own mod list. Saves are independent of the profile (save
sets): switching profiles does not touch them unless you enable
"follow the profile's save set" mode.

```
fh2mm profile create hardcore --name "Hardcore"
fh2mm profile clone default casual --name "Casual"
fh2mm profile activate hardcore
fh2mm profile list
fh2mm saveset list
fh2mm saveset activate hardcore
```

In the GUI, when "follow the profile's save set" mode is already enabled, you
can choose a new profile's save set while creating it: keep the current saves,
create an empty one, clone the active one, or use an existing one. Linking or
changing the save set asks for confirmation (with a "don't ask again" option);
the setting can be re-enabled in Settings.

### Exporting and importing profiles

`profile export` writes a `.fh2profile` file (TOML) with the mod list, its
order, state and hashes; it does not include mod files or saves.
`profile import` restores it under a new identifier; if it already exists, a
suffix is added (`-2`, `-3`, ...). Mods that are missing from the destination
game library are skipped and reported on screen: install them separately and
add them again.

```
fh2mm profile export default --output default-profile.fh2profile
fh2mm profile export default --output existing.fh2profile --force
fh2mm profile import default-profile.fh2profile
fh2mm profile import default-profile.fh2profile --id other --name "Other profile"
```

### Main commands

| Command | What it does |
|---|---|
| `fh2mm instance add\|list\|use` | Register and select game installations |
| `fh2mm mod import\|list` | Import and list mods |
| `fh2mm profile create\|list\|clone\|delete\|activate` | Manage profiles |
| `fh2mm profile add-mod\|remove-mod\|enable\|disable\|move` | Edit the active profile |
| `fh2mm profile export\|import` | Move profiles between machines |
| `fh2mm saveset create\|list\|clone\|activate\|export\|import` | Manage save sets |
| `fh2mm conflicts` | Show conflicts between mods |
| `fh2mm deploy [--dry-run]` / `restore` / `repair` | Act on the game folder |
| `fh2mm launch` | Deploy and launch the game through Steam |
| `fh2mm status` | Instance and deployment status |

Use `--instance <id>` on any command to target an instance other than the
active one. `fh2mm <command> --help` shows the options.

## Graphical interface

Run `fh2mm-gui.exe`. You can drag `.zip`/`.7z`/`.rar` files onto the window to
import them, and run the rest of the flow (instances, profiles, deployment,
restoration and launching) from the interface. Saves is organized as a list of
save sets with a detail panel, per-row backups and dialogs to create, clone or
rename.

## Linux

On Linux the game is detected in the usual Steam folders (including the Flatpak
package) and launched with `steam://rungameid`, just like on Windows. Launching
the `.exe` directly is not available: use Steam so Proton handles the game.

Save management copies files between the save set and the game, just like on
Windows. An old `instance.toml` with `save_strategy = "junction"` still loads,
and the first save operation converts the link into a real folder after making
a backup.

## Portable mode

On Windows data is stored in `%APPDATA%\fh2mm\`; on Linux in
`$XDG_DATA_HOME/fh2mm` or, if that variable is not set, in
`~/.local/share/fh2mm`. To use the program in portable mode, create an empty
file named `portable.flag` in the same folder as the executable: data will then
be stored in `data/` next to it.

```
fh2mm/
  fh2mm (or fh2mm.exe)
  fh2mm-gui (or fh2mm-gui.exe)
  README.md
  portable.flag   <- create it to enable portable mode
  data/           <- created automatically
```

## Activity log

Operations are written to a log file:

- Windows: `%APPDATA%\fh2mm\logs\fh2mm.log`
- Linux: `$XDG_DATA_HOME/fh2mm/logs/fh2mm.log` (or `~/.local/share/fh2mm/logs/`)
- Portable: `data/logs/fh2mm.log`

Set the `RUST_LOG` variable (for example `RUST_LOG=fh2mm=debug`) to change the
level of detail.

## Safety

- The manager only writes inside the game folder, its library in the data
  directory (`games\<game>\`), and what is listed in `state\deployed.json`.
- Before changing a game file it saves the original in
  `instances\<id>\state\backup\`. If the folder already looks like it was
  modded by another copy of the manager, it refuses to deploy and asks you to
  verify the files in Steam.
- Close the game before deploying or restoring; the manager detects it and
  blocks the operation while the process is open.

## Development

Requires Rust 1.88 or later (edition 2024) and a C++ compiler: MSVC Build Tools
on Windows or `g++` on Linux, because the RAR extractor compiles embedded
libunrar. On Linux, the GUI needs `pkg-config` and the X11, Wayland and OpenGL
development libraries (`libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`,
`libxcb*-dev`, `libgl1-mesa-dev`, `libegl1-mesa-dev`). Usual checks:

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

Continuous integration runs formatting, Clippy with `-D warnings` and the tests
on Windows and Linux, plus `cargo audit`. The full technical documentation
starts at [`docs/en/README.md`](docs/en/README.md). A Spanish translation lives
in [`docs/es/README.md`](docs/es/README.md).

## License

MIT. See [LICENSE](LICENSE). The RAR extractor uses the libunrar code bundled
with the `unrar` crate, distributed under the UnRAR license (it can only
extract, not create RAR archives).
