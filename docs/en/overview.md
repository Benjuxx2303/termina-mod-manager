# Overview

Mod manager for **Fear & Hunger 2: Termina** (Steam AppID 2171440) and other
RPG Maker games, written in Rust for Windows and Linux x64. It installs, orders
and deploys mods without permanently modifying the game folder, manages
profiles and save sets, and launches the game through Steam or directly
(Windows only).

## Features

- **Multiple instances** of the same game, each with its own active profile and
  save set.
- **Per-game mod library**: every instance of a game shares the mods; different
  games never mix.
- **Profiles** with priority order, snapshots, and export/import.
- **Save sets** independent of profiles and deployments.
- **Import** of `.zip`, `.7z` and `.rar`, with drag and drop in the GUI.
- **Non-destructive deployment** with backups of the originals and full
  restoration.
- **Conflict detection** between mods.
- **Steam launch** (keeps Steam Input and playtime) or direct executable
  launch.
- **Game definitions** for other titles built on the same engine.
- **Multi-language interface** without recompiling.

## Binaries

| Binary | Description |
|---|---|
| `fh2mm.exe` | Command-line interface |
| `fh2mm-gui.exe` | Graphical interface (eframe/egui) |

On Linux the binaries have no extension: `fh2mm` and `fh2mm-gui`.

## Requirements

- 64-bit Windows 10 or 11, or Linux x64 with the game run through Proton.
- The game installed (for Fear & Hunger 2: Termina, the Steam version).
- No administrator privileges: saves are copied between the save set and the
  game folder, the same way on Windows and Linux.
- To build: see [Development](development.md).

## Installation and quick start

There is no installer. Extract the portable package and run `fh2mm-gui.exe`
(`fh2mm-gui` on Linux). If an empty `portable.flag` exists next to the
executable, data lives in `data/`; otherwise in `%APPDATA%\fh2mm\` on Windows
or `$XDG_DATA_HOME/fh2mm` (`~/.local/share/fh2mm`) on Linux.

Minimal CLI flow:

```
fh2mm instance add --name "Termina"
fh2mm mod import C:\path\BetterSaves.zip
fh2mm profile add-mod better-saves
fh2mm deploy
fh2mm launch
```

In the GUI, drag the `.zip`/`.7z`/`.rar` files onto the window and follow the
instance, profile, deployment and launch flow.

Logs:

- Windows: `%APPDATA%\fh2mm\logs\fh2mm.log`
- Linux: `$XDG_DATA_HOME/fh2mm/logs/fh2mm.log`
- Portable: `data/logs/fh2mm.log`

Set `RUST_LOG` (for example `RUST_LOG=fh2mm=debug`) to adjust the level of
detail.

## Concepts

| Concept | What it is |
|---|---|
| **Game** | Definition in `games/<id>.toml`: engine, content root, executable, AppID, save path and managed files |
| **Instance** | A concrete installation: its folder, profiles, active save set and deployment state |
| **Library** | `games/<game_id>/mods/`: mods shared by every instance of that game |
| **Mod** | Library folder with `mod.toml` and `files/`, using paths relative to the game folder |
| **Profile** | Ordered mod list with enabled/disabled state; the last enabled mod wins |
| **Save set** | Saved-game folder independent of profiles and deployment |
| **Deployment** | Bringing the game folder to the state of the active profile, with backups |
| **Snapshot** | Saved copy of a profile's state |

## Project status

Implemented: instances, profiles, mod library, `.zip`/`.7z`/`.rar` import,
deployment, restoration, conflicts, save sets, Steam, GUI, CLI, i18n,
confirmations, native pickers, profile snapshots, game definitions and portable
packages for Windows and Linux.

| Phase | Content | Status |
|---|---|---|
| 0 | Game reconnaissance | Done |
| 1 | Workspace, paths, models, basic CLI | Done |
| 2 | `.zip` and `.7z` import | Done |
| 3 | Deployment, restoration and conflicts | Done |
| 4 | Saves (replaced by save sets) | Done via phase 10 |
| 5 | Steam: detection and launch | Done |
| 6 | Adapters (`plugins.js`) | Done |
| 7 | Graphical interface | Done |
| 8 | Polish and portable package | Done |
| 9 | Languages and `lang check` | Done |
| 10 | Save sets and v1 migration | Done |
| 11 | Confirmations and pickers | Done |
| 12 | Profiles: snapshots, export and import | Done |
| 13 | Game definitions and dual launch | Done |

Pending:

- Manual testing in a real Proton prefix and on X11/Wayland.
- Fonts for Chinese, Japanese, Korean and Arabic.
- Automatic mod download and updates.
- Support for the first Fear & Hunger.
