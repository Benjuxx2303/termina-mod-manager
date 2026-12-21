# CLI reference

Syntax: `fh2mm [--instance <id>] <command>`.

```
instance add --name <n> [--game-dir <path>] [--id <id>] [--game <game_id>]
instance list | use <id> | delete <id> [--yes]
instance edit <id> [--game-dir <path>] [--new-id <id>] [--steam-app-id <n> | --clear-steam-app-id]
instance order <ids...>

mod import <archive> [--id <id>] [--name <n>] [--prefix <prefix>]
mod list

profile create <id> [--name <n>] | list | mods [profile] | clone <source> <destination> [--name <n>]
profile add-mod | remove-mod | enable | disable | move <mod> [pos]
profile activate <id> | delete <id> [--yes]
profile save [--name <n>] | snapshots
profile load <snapshot> [--yes] | load-file <archive> [--yes] | restore [--yes]
profile export <id> --output <file> [--force] | import <file> [--id] [--name]
profile set-save-set <id> <set> | clear-save-set <id>

saveset list | create <id> [--name <n>] | clone <source> <destination> [--name <n>]
saveset rename <id> <name> | delete <id> [--yes] | activate <id>
saveset export <id> --output <file> [--force] | import <file> [--id] [--name]
saveset open <id> | detach [--yes] | adopt [--name <n>] | switch-mode <keep|follow_profile>

deploy [--dry-run] | restore [--yes] | repair
launch [--steam | --exe] | conflicts | status
lang check <code>
update --check [--channel stable|nightly]
data export <zip>
data import <source> [--only defs,mods,instances,savesets] [--yes]
```

Use `--instance <id>` to select an instance other than the active one, and
`fh2mm <command> --help` to see the options. `launch --exe` only works on
Windows; on Linux the game must be launched through Steam.

`update --check` queries the public GitHub Releases API and prints whether the
installed version is up to date or which version is available, with its URL.
`--channel stable` follows releases from `main` and `nightly` follows
GitHub prereleases from `dev` (`vX.Y.Z-nightly.N`); without the flag it uses
`update_channel` from `config.toml`. It only checks; it does not download or
replace anything.

`data export` writes a ZIP with game definitions, the mod library, instances
with profiles and save sets (without configuration, deployment state, logs,
downloads or temporary files). `data import` accepts that ZIP, a portable
folder containing `data/`, or the data folder itself; it backs up the affected
data under `data/state/backup/import-<stamp>/` (with `report.toml`) before
overwriting, never touches game folders, and asks for confirmation unless
`--yes` is passed.
