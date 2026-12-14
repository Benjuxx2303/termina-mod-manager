# Perfiles

Cada perfil mantiene una lista ordenada de mods y su estado
habilitado/deshabilitado en `profiles/<id>/profile.toml`. El orden es
prioridad: el último mod habilitado gana cuando dos proporcionan la misma ruta.

Un perfil puede apuntar opcionalmente a un conjunto de guardados (`save_set`).
La gestión de guardados está desactivada por defecto; consulta
[Conjuntos de guardados](saves.md).

## Instantáneas

- Cada perfil tiene un estado de trabajo y copias guardadas en
  `profiles/<id>/snapshots/`.
- **Guardar** crea una instantánea con nombre y fecha.
- **Cargar** aplica una instantánea o un `.fh2profile`; si hay cambios sin
  guardar, pide confirmación.
- **Restaurar** vuelve a la última instantánea guardada.
- La GUI muestra un indicador de cambios sin guardar.
- Se conservan las últimas 20 instantáneas automáticas (`snapshot_limit`); las
  que tienen nombre manual no rotan.

## Exportación e importación (`.fh2profile`)

- TOML con mods, versiones, orden y hashes.
- No incluye archivos de mods ni guardados.
- La importación crea un perfil nuevo; si el identificador ya existe, se agrega
  un sufijo (`-2`, `-3`, ...).
- Los mods que faltan en la biblioteca de destino se informan y se omiten.

«Restaurar perfil» y «Restaurar juego original» son acciones distintas y se
etiquetan de forma diferente.
