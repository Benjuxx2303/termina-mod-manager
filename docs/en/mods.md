# Mods

Mods are stored once per game in `games/<game_id>/mods/<mod_id>/`. Every
instance of that game shares the library; different games never do. Deleting a
mod removes it from the library and from the profiles of every instance of the
game, but already deployed files stay in the game until the next deployment.

## Import pipeline

1. Copy the original archive to `games/<game>/downloads/`.
2. Extract to `games/<game>/tmp/` (`.zip` with `zip`, `.7z` with
   `sevenz-rust2`, `.rar` with `unrar`).
3. Reject entries with `..`, absolute paths or a drive letter (zip-slip), and
   names Win32 would reinterpret (`:`, control characters, trailing dots or
   spaces, reserved devices such as `CON` or `NUL`, also `NUL.txt`).
   Backslashes are treated as separators on every platform. For `.rar`, links
   (symbolic or reparse), encrypted files and multi-volume archives are also
   rejected.
4. Detect the mod root: drop a redundant top-level folder and add
   `content_root` when missing (for example `js/...` → `www/js/...`).
5. Mods that contain only `.js` are marked `kind = "plugin"` and placed under
   `<content_root>/js/plugins/`.
6. Files that do not belong to the game (README, LICENSE, screenshots) go to
   `extra/`.
7. The CLI lets you correct the prefix with `--prefix`; the GUI applies the
   heuristic.
8. Write `mod.toml`, move everything into `files/` and compute hashes with
   `blake3`.

## Conflicts

A conflict exists when two or more enabled mods provide the same path. The
interface shows a table with path, winner and losers by visible mod name, a
search box, per-mod counters (click one to filter) and a tag for managed
shared files. The winner is the last mod in the profile order.

## Managed files and adapters

`www/js/plugins.js` is not overwritten: the adapter reads the original (or the
backup copy), merges the mod entries and generates the file. The original is
kept in `state/adapters.json` so it can be restored.

The other managed file (`www/index.html`) is still treated as a normal
conflict.

See [Deployment](deployment.md) for how enabled mods reach the game folder.
