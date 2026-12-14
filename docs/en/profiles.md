# Profiles

Each profile keeps an ordered mod list and its own enabled/disabled state in
`profiles/<id>/profile.toml`. Order is priority: the last enabled mod wins when
two mods provide the same path.

A profile can optionally point to a save set (`save_set`). Save management is
off by default; see [Save sets](saves.md).

## Snapshots

- Each profile has a working state and saved snapshots in
  `profiles/<id>/snapshots/`.
- **Save** creates a named, dated snapshot.
- **Load** applies a snapshot or a `.fh2profile`; with unsaved changes it asks
  for confirmation.
- **Restore** goes back to the last saved snapshot.
- The GUI shows an unsaved-changes indicator.
- The last 20 automatic snapshots are kept (`snapshot_limit`); manually named
  ones are not rotated.

## Export and import (`.fh2profile`)

- TOML with mods, versions, order and hashes.
- Does not include mod files or saves.
- Import creates a new profile; if the identifier already exists, a suffix is
  added (`-2`, `-3`, ...).
- Mods missing from the destination game library are reported and skipped.

"Restore profile" and "Restore original game" are different actions and are
labeled differently.
