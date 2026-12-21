# Arquitectura

## Espacio de trabajo

Workspace de Cargo:

```
fh2mm/
  Cargo.toml                # [workspace]
  crates/
    fh2mm-core/             # lógica, sin UI ni impresiones
    fh2mm-cli/              # binario fh2mm.exe
    fh2mm-gui/              # binario fh2mm-gui.exe
  assets/
    games/                  # definiciones embebidas (include_str!)
    lang/                   # catálogos de idioma embebidos (include_str!)
  docs/
```

Módulos del core: `paths`, `config`, `game`, `instance`, `modpack`, `profile`,
`archive`, `deploy`, `adapters`, `saveset`, `snapshot`, `steam`, `launch`,
`i18n`, `logging`, `migrate`, `transfer`, `clock`, `toml_io` y `error`.

## Principios

- El core no imprime, no pregunta y no contiene texto para personas: devuelve
  tipos y errores tipados (`thiserror`).
- La CLI y la GUI son capas finas.
- Sin `unwrap()` ni `expect()` fuera de las pruebas.
- Todas las pruebas usan directorios temporales (`tempfile`); nunca se toca una
  instalación real.

## Diseño de datos

Directorio de datos: `%APPDATA%\fh2mm\` en Windows, `$XDG_DATA_HOME/fh2mm` (o
`~/.local/share/fh2mm`) en Linux, o `data/` en modo portátil.

```
fh2mm\
  config.toml                 # schema = 3
  lang\<code>.toml            # idiomas agregados por el usuario
  logs\fh2mm.log
  games\
    <game_id>.toml            # definiciones proporcionadas por el usuario
    <game_id>\
      downloads\              # archivos originales importados
      mods\<mod_id>\
        mod.toml
        files\                # archivos con rutas relativas a game_dir
        extra\                # archivos que no pertenecen al juego
      tmp\                    # extracción temporal
  instances\<instance_id>\
    instance.toml             # schema = 3
    profiles\<profile_id>\
      profile.toml
      snapshots\              # copias guardadas del perfil
    savesets\<ss_id>\
      saveset.toml
      saves\                  # guardados del conjunto
      backups\<date>\         # respaldos con fecha
    state\
      deployed.json           # qué está desplegado ahora
      pending.json            # plan en curso
      adapters.json           # estado del adaptador plugins.js
      backup\                 # originales reemplazados
      backup\migration-vN-<date>\
```

Los identificadores (`id`) son slugs: letras minúsculas, dígitos y guiones. En
la GUI, los perfiles se crean solo con nombre; el id se deriva automáticamente.

Los esquemas están documentados en [Formatos de archivo](file-formats.md).

Datos portables (`transfer`): `data export` crea un ZIP con definiciones, mods,
instancias/perfiles y conjuntos de guardados (marcador `fh2mm-data.toml`,
formato 1) e `data import` acepta ese ZIP o una carpeta portable (`data/` o su
carpeta padre), valida cada ruta, respalda los datos afectados en
`state/backup/import-<fecha>/` y escribe allí `report.toml`.
