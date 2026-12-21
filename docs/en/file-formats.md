# File formats

All paths are stored with `/`. They are compared case-insensitively on Windows
and case-sensitively on Linux.

## `config.toml`

```toml
schema = 3
active_instance = "steam"
language = "es"                    # absent = system language
last_dir = "D:/Mods"
snapshot_limit = 20
deploy_before_launch = true
show_console = false
confirm_save_set_switch = true     # ask before linking a save set to a profile
check_updates = true               # absent = check on GUI startup
update_channel = "stable"          # stable (main) | nightly (dev prereleases); absent = stable
instance_order = ["steam"]         # optional selector order; absent = alphabetical
```

## Game definition (`<id>.toml`)

```toml
id = "fh2-termina"
name = "Fear & Hunger 2: Termina"
engine = "rpgmaker-mv"             # rpgmaker-mv | rpgmaker-mz | rpgmaker-2000-2003 | rpgmaker-xp | rpgmaker-vx | rpgmaker-vx-ace | other
content_root = "www"               # "" in MZ games
exe = "Game.exe"
steam_app_id = 2171440             # optional
save_dir = "www/save"              # relative to game_dir
managed_files = ["www/js/plugins.js", "www/index.html"]
mod_roots = ["js", "data", "img", "audio", "fonts", "movies", "mods"]
launch_args = []
```

A user definition in `<data>/games/<id>.toml` replaces the embedded one with
the same id.

## `instance.toml`

```toml
schema = 3
id = "steam"
name = "Termina (Steam)"
game_dir = "D:/SteamLibrary/steamapps/common/Fear & Hunger 2 Termina"
game = "fh2-termina"
steam_app_id = 2171440             # optional per-instance override of the definition's AppID
deploy_method = "auto"             # auto | hardlink | copy
active_profile = "default"
active_save_set = "original"       # absent = saves are not managed
profile_switch_saves = "keep"      # keep | follow_profile
```

The `save_strategy` field from older versions is ignored when reading.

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

Files live in `files/` with paths relative to `game_dir` (for example
`www/js/plugins/BetterSaves.js`). Discarded files are listed in
`ignored_files` and stored in `extra/`.

## `profile.toml`

```toml
id = "default"
name = "Default"

# Order is priority: the last enabled mod wins on a conflict.
[[mods]]
id = "better-saves"
enabled = true

[[mods]]
id = "quick-save"
enabled = false

save_set = "original"              # optional; only with profile_switch_saves = "follow_profile"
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
