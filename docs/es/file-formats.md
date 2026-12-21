# Formatos de archivo

Todas las rutas se guardan con `/`. Se comparan sin distinguir mayúsculas en
Windows y con distinción en Linux.

## `config.toml`

```toml
schema = 3
active_instance = "steam"
language = "es"                    # ausente = idioma del sistema
last_dir = "D:/Mods"
snapshot_limit = 20
deploy_before_launch = true
show_console = false
confirm_save_set_switch = true     # pedir confirmación al enlazar un conjunto de guardados a un perfil
check_updates = true               # ausente = comprobar al iniciar la GUI
update_channel = "stable"          # stable (main) | nightly (prelanzamientos de dev); ausente = stable
instance_order = ["steam"]         # orden opcional del selector; ausente = alfabético
```

## Definición de juego (`<id>.toml`)

```toml
id = "fh2-termina"
name = "Fear & Hunger 2: Termina"
engine = "rpgmaker-mv"             # rpgmaker-mv | rpgmaker-mz | rpgmaker-2000-2003 | rpgmaker-xp | rpgmaker-vx | rpgmaker-vx-ace | other
content_root = "www"               # "" en juegos MZ
exe = "Game.exe"
steam_app_id = 2171440             # opcional
save_dir = "www/save"              # relativa a game_dir
managed_files = ["www/js/plugins.js", "www/index.html"]
mod_roots = ["js", "data", "img", "audio", "fonts", "movies", "mods"]
launch_args = []
```

Una definición del usuario en `<data>/games/<id>.toml` reemplaza a la embebida
con el mismo id.

## `instance.toml`

```toml
schema = 3
id = "steam"
name = "Termina (Steam)"
game_dir = "D:/SteamLibrary/steamapps/common/Fear & Hunger 2 Termina"
game = "fh2-termina"
steam_app_id = 2171440             # opcional; AppID propio que reemplaza al de la definición
deploy_method = "auto"             # auto | hardlink | copy
active_profile = "default"
active_save_set = "original"       # ausente = los guardados no se gestionan
profile_switch_saves = "keep"      # keep | follow_profile
```

El campo `save_strategy` de versiones anteriores se ignora al leer.

## `mod.toml`

```toml
id = "better-saves"
name = "Better Saves"
version = "1.9.1"
source_archive = "downloads/BetterSaves.zip"
imported_at = "2026-12-02T20:00:00-03:00"
notes = ""
kind = "plugin"                    # plugin | overhaul | unknown
```

Los archivos viven en `files/` con rutas relativas a `game_dir` (por ejemplo
`www/js/plugins/BetterSaves.js`). Los archivos descartados se listan en
`ignored_files` y se guardan en `extra/`.

## `profile.toml`

```toml
id = "default"
name = "Default"

# El orden es prioridad: el último mod habilitado gana en un conflicto.
[[mods]]
id = "better-saves"
enabled = true

[[mods]]
id = "quick-save"
enabled = false

save_set = "original"              # opcional; solo con profile_switch_saves = "follow_profile"
```

## `saveset.toml`

```toml
id = "original"
name = "Original"
created_at = "2026-12-02T20:00:00-03:00"
```

## `deployed.json`

```json
{
  "version": 1,
  "profile": "default",
  "deployed_at": "2026-12-02T20:05:00-03:00",
  "entries": [
    {
      "path": "www/js/plugins/BetterSaves.js",
      "mod": "better-saves",
      "method": "hardlink",
      "hash": "<blake3>",
      "backup": null
    }
  ]
}
```
