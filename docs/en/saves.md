# Save sets

Saves are an entity independent of profiles (since v2), so restoring the
original game does not bring back old saves. Each set lives in
`instances/<inst>/savesets/<id>/saves/`; the instance stores `active_save_set`.

## Rules

- **Only save-set operations modify saves.** `deploy`, `restore`, `repair` and
  profile changes never touch them.
- A profile can be linked to a save set (`save_set`), and the instance can
  enable `profile_switch_saves = "follow_profile"`. The default is `keep`;
  enabling `follow_profile` requires confirming a risk warning.
- With `follow_profile`, the new-profile dialog lets you keep the current
  saves, create an empty set, clone the active one or link an existing one.
  With `keep`, that section is not shown.
- Linking or changing a profile's save set asks for confirmation (unless
  disabled in Settings or with "don't ask again"). If the profile is active,
  the change is applied immediately after a backup; otherwise it is applied
  when the profile is activated.
- When an installation is adopted, existing saves are moved (after a backup)
  into the "Original" save set.

## Operations

Create, clone, rename, delete (with confirmation), activate, export, import,
open folder, back up, restore a backup and "Stop managing saves".

- In the GUI, create and clone ask only for the display name and derive the id
  with `paths::slugify`; if the name does not produce a valid id or the id
  already exists, it is rejected.
- The CLI keeps explicit ids (`saveset create <id>`, `saveset clone <source>
  <destination>`) for scripting.
- The Saves page uses a list of save sets on the left and a detail panel on the
  right. Create, clone and rename open a name dialog; import uses the native
  `.zip` picker; each backup row has its own "Restore" button. When the
  selected save set is deleted, the view falls back to the active set, then to
  the first one, then to the empty state.
- Export suggests `instance-profile-saveset-YYYYMMDD_HHMM.zip`, for example
  `fear-hunger-2-termina-default-my-run-20261204_1644.zip`. Parts are
  lowercased, invalid Windows characters become hyphens, and empty parts are
  omitted.

## Storage and backups

- Mechanism: file copies on Windows and Linux. There are no junctions or
  symlinks.
- Before changing anything, a dated backup is made in
  `savesets/<id>/backups/<date>/`, and the operation is blocked if the game is
  running.
- A Windows instance whose game save folder is still a junction is converted on
  the first save operation: the link is backed up, the link is deleted, and the
  set is copied into a real folder. If the link points outside
  `savesets/<instance>/`, the operation is refused without touching it
  (`error.unexpected_save_link`).
- Restoring a backup overwrites the set after confirmation and keeps a copy of
  the current state first. Backups are never deleted automatically.
- When restoring the original game, the confirmation states that saves are not
  modified.

Fear & Hunger 2 saves in `www/save` and does not use Steam Cloud in the
inspected installation. The files are compressed with LZString: the manager
only copies them and never interprets them.
