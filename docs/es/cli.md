# Referencia de la CLI

Sintaxis: `fh2mm [--instance <id>] <command>`.

```
instance add --name <n> [--game-dir <path>] [--id <id>] [--game <game_id>]
instance list | use <id> | delete <id> [--yes]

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
update --check
```

Usa `--instance <id>` para seleccionar una instancia distinta de la activa, y
`fh2mm <command> --help` para ver las opciones. `launch --exe` solo funciona en
Windows; en Linux el juego debe lanzarse a través de Steam.

`update --check` consulta la API pública de GitHub Releases e indica si la
versión instalada está al día o qué versión hay disponible, con su URL. Solo
comprueba; no descarga ni reemplaza nada.
