# Termina Mod Manager

[English](README.md) | Español

Gestor de mods para **Fear & Hunger 2: Termina** (Steam). Instala mods en una
biblioteca por juego, crea perfiles con su propia lista de mods, gestiona
conjuntos de guardados, despliega los mods en la carpeta del juego, restaura los
originales y lanza el juego a través de Steam.

Hay dos ejecutables (con extensión `.exe` en Windows):

- `fh2mm` — interfaz de línea de comandos.
- `fh2mm-gui` — interfaz gráfica con arrastrar y soltar.

Funciona en Windows 10/11 y en Linux x64 con el juego instalado a través de
Steam y ejecutado con Proton.

## Inicio rápido (CLI)

En el primer uso, registra la instalación del juego. La carpeta se detecta desde
Steam; si no aparece, pásala con `--game-dir`.

```
fh2mm instance add --name "Termina"
```

Importa mods (`.zip`, `.7z` o `.rar`) y gestiónalos en el perfil activo:

```
fh2mm mod import C:\ruta\BetterSaves.zip
fh2mm mod list
fh2mm profile add-mod better-saves
fh2mm profile mods
```

Los mods se guardan en la biblioteca del juego (`games\<juego>\mods\`): todas
las instancias del mismo juego los comparten y juegos distintos nunca se
mezclan. Borrar un mod lo quita de la biblioteca y de los perfiles de todas las
instancias de ese juego.

Despliega el perfil activo y lanza el juego:

```
fh2mm deploy            # copia los mods en la carpeta del juego
fh2mm launch            # despliega y lanza el juego a través de Steam
fh2mm status            # qué está desplegado ahora
fh2mm restore           # quita los mods y deja el juego como estaba
```

Si un despliegue se interrumpe, `fh2mm repair` vuelve a dejar coherente la
carpeta del juego.

### Perfiles y guardados

Cada perfil mantiene su propia lista de mods. Los guardados son independientes
del perfil (conjuntos de guardados): cambiar de perfil no los toca salvo que se
active el modo «seguir el conjunto de guardados del perfil».

```
fh2mm profile create hardcore --name "Hardcore"
fh2mm profile clone default casual --name "Casual"
fh2mm profile activate hardcore
fh2mm profile list
fh2mm saveset list
fh2mm saveset activate hardcore
```

En la GUI, cuando el modo «seguir el conjunto de guardados del perfil» ya está
activado, al crear un perfil puedes elegir su conjunto de guardados: mantener
los actuales, crear uno vacío, clonar el activo o usar uno existente. Enlazar o
cambiar el conjunto de guardados pide confirmación (con la opción «no volver a
preguntar»); el ajuste se reactiva en Ajustes.

### Exportar e importar perfiles

`profile export` escribe un archivo `.fh2profile` (TOML) con la lista de mods,
su orden, estado y hashes; no incluye archivos de mods ni guardados.
`profile import` lo restaura con un identificador nuevo; si ya existe, agrega un
sufijo (`-2`, `-3`, ...). Los mods que faltan en la biblioteca de destino se
omiten y se informan en pantalla: instálalos aparte y agrégalos de nuevo.

```
fh2mm profile export default --output default-profile.fh2profile
fh2mm profile export default --output existing.fh2profile --force
fh2mm profile import default-profile.fh2profile
fh2mm profile import default-profile.fh2profile --id other --name "Otro perfil"
```

### Comandos principales

| Comando | Qué hace |
|---|---|
| `fh2mm instance add\|list\|use` | Registra y selecciona instalaciones del juego |
| `fh2mm mod import\|list` | Importa y lista mods |
| `fh2mm profile create\|list\|clone\|delete\|activate` | Gestiona perfiles |
| `fh2mm profile add-mod\|remove-mod\|enable\|disable\|move` | Edita el perfil activo |
| `fh2mm profile export\|import` | Mueve perfiles entre máquinas |
| `fh2mm saveset create\|list\|clone\|activate\|export\|import` | Gestiona conjuntos de guardados |
| `fh2mm conflicts` | Muestra conflictos entre mods |
| `fh2mm deploy [--dry-run]` / `restore` / `repair` | Actúa sobre la carpeta del juego |
| `fh2mm launch` | Despliega y lanza el juego a través de Steam |
| `fh2mm status` | Estado de la instancia y del despliegue |

Usa `--instance <id>` en cualquier comando para apuntar a una instancia distinta
de la activa. `fh2mm <command> --help` muestra las opciones.

## Interfaz gráfica

Ejecuta `fh2mm-gui.exe`. Puedes arrastrar archivos `.zip`/`.7z`/`.rar` a la
ventana para importarlos y hacer el resto del flujo (instancias, perfiles,
despliegue, restauración y lanzamiento) desde la interfaz. Guardados se organiza
como una lista de conjuntos con panel de detalle, respaldos por fila y diálogos
para crear, clonar o renombrar.

## Linux

En Linux el juego se detecta en las carpetas habituales de Steam (incluido el
paquete Flatpak) y se lanza con `steam://rungameid`, igual que en Windows. No
está disponible lanzar el `.exe` directamente: usa Steam para que Proton se
encargue del juego.

La gestión de guardados copia archivos entre el conjunto y el juego, igual que
en Windows. Un `instance.toml` antiguo con `save_strategy = "junction"` todavía
carga, y la primera operación de guardados convierte el enlace en una carpeta
real después de hacer un respaldo.

## Modo portátil

En Windows los datos se guardan en `%APPDATA%\fh2mm\`; en Linux en
`$XDG_DATA_HOME/fh2mm` o, si esa variable no está definida, en
`~/.local/share/fh2mm`. Para usar el programa en modo portátil, crea un archivo
vacío llamado `portable.flag` en la misma carpeta que el ejecutable: los datos
se guardarán en `data/` junto a él.

```
fh2mm/
  fh2mm (o fh2mm.exe)
  fh2mm-gui (o fh2mm-gui.exe)
  README.md
  portable.flag   <- créalo para activar el modo portátil
  data/           <- se crea automáticamente
```

## Registro de actividad

Las operaciones se escriben en un archivo de registro:

- Windows: `%APPDATA%\fh2mm\logs\fh2mm.log`
- Linux: `$XDG_DATA_HOME/fh2mm/logs/fh2mm.log` (o `~/.local/share/fh2mm/logs/`)
- Portátil: `data/logs/fh2mm.log`

Define la variable `RUST_LOG` (por ejemplo `RUST_LOG=fh2mm=debug`) para cambiar
el nivel de detalle.

## Seguridad

- El gestor solo escribe dentro de la carpeta del juego, su biblioteca en el
  directorio de datos (`games\<juego>\`) y lo que figura en
  `state\deployed.json`.
- Antes de cambiar un archivo del juego guarda el original en
  `instances\<id>\state\backup\`. Si la carpeta ya parece modificada por otra
  copia del gestor, se niega a desplegar y pide verificar los archivos en Steam.
- Cierra el juego antes de desplegar o restaurar; el gestor lo detecta y bloquea
  la operación mientras el proceso está abierto.

## Desarrollo

Requiere Rust 1.88 o posterior (edición 2024) y un compilador de C++: MSVC
Build Tools en Windows o `g++` en Linux, porque el extractor RAR compila
libunrar embebido. En Linux, la GUI necesita `pkg-config` y las bibliotecas de
desarrollo de X11, Wayland y OpenGL (`libxkbcommon-dev`, `libwayland-dev`,
`libx11-dev`, `libxcb*-dev`, `libgl1-mesa-dev`, `libegl1-mesa-dev`). Comandos
habituales:

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

La integración continua ejecuta formato, Clippy con `-D warnings` y las pruebas
en Windows y Linux, además de `cargo audit`. La documentación técnica completa
está en [`docs/es/README.md`](docs/es/README.md); la versión en inglés, en
[`docs/en/README.md`](docs/en/README.md).

## Licencia

MIT. Consulta [LICENSE](LICENSE). El extractor RAR usa el código de libunrar
incluido con el crate `unrar`, distribuido bajo la licencia UnRAR (solo puede
extraer, no crear archivos RAR).
