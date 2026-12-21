# Juegos y lanzamiento

Todo lo específico de un juego vive en su definición (`games/<id>.toml`). La
definición de Fear & Hunger 2 está embebida; el usuario puede agregar más en
`<data>/games/`. Los campos están documentados en
[Formatos de archivo](file-formats.md).

## Agregar un juego

El asistente «Agregar juego» de la GUI elige la carpeta, detecta el motor y
genera un borrador editable de la definición:

- RPG Maker MV si existe `www/js/rpg_core.js` o `js/rpg_core.js`.
- RPG Maker MZ si existe `js/rmmz_core.js` en la raíz.
- Motores antiguos, detectados por sus archivos de scripts/datos o librerías
  RGSS: RPG Maker 2000/2003 (`RPG_RT.exe` + `RPG_RT.ldb`), XP (`.rxdata`/
  `.rgssad`/`RGSS1*`), VX (`.rvdata`/`.rgss2a`/`RGSS2*`) y VX Ace (`.rvdata2`/
  `.rgss3a`/`RGSS3*`). Son informativos; solo MV y MZ generan los archivos
  gestionados y la raíz de contenido por defecto.

Ajustes muestra el motor detectado en la carpeta actual del juego de la instancia.

Un juego sin Steam no tiene `steam_app_id`. El mismo motor no implica
compatibilidad de mods: los recursos cifrados o las estructuras distintas
pueden no funcionar con overhauls.

## Lanzamiento

- **A través de Steam**: `steam://rungameid/<appid>`; mantiene Steam Input y el
  tiempo de juego.
- **Directo** (solo Windows): ejecuta el `exe` con `launch_args` y `game_dir`
  como directorio de trabajo.
- En Linux solo se ofrece el lanzamiento por Steam; `launch --exe` se rechaza
  porque un `.exe` necesita Proton.
- Ambos despliegan primero el perfil activo si «desplegar antes de lanzar» está
  activado (por defecto), y ambos se bloquean si el juego ya está en ejecución.

## Carpeta del juego

La carpeta del juego de la instancia se puede abrir en el gestor de archivos
del sistema desde el menú «Más opciones» de la cabecera o desde Ajustes. Si la
carpeta ya no existe, la GUI muestra `error.invalid_game_dir`.

## Editar una instancia

Ajustes permite editar la instancia activa: cambiar su carpeta de juego, su
identificador (se renombra `instances/<id>/` y se actualizan `active_instance` e
`instance_order` en `config.toml`), fijar un AppID de Steam propio de la
instancia y reordenar las instancias del selector con «Subir»/«Bajar» (la instancia activa
es la que se muestra al iniciar el programa).

Cambiar la carpeta del juego se rechaza si el juego está en ejecución, si hay
un despliegue pendiente o si existe `deployed.json` (hay que restaurar antes).
Si hay un conjunto de guardados activo, se copia en la carpeta nueva tras
respaldar los guardados que hubiera; la carpeta antigua no se modifica. Los
cambios de ubicación e identificador piden confirmación; la CLI tiene
`instance edit` e `instance order`.

## Datos de Steam

Al añadir una instancia, el AppID y el nombre visible del juego se buscan en
los manifiestos locales de Steam (`libraryfolders.vdf` y `appmanifest_*.acf`),
sin conexión y sin llamar a ninguna API web:

- Por carpeta: se compara la carpeta de instalación con
  `steamapps/common/<installdir>` de cada manifiesto.
- Por nombre: se compara el nombre del juego (sin distinguir mayúsculas) con el
  `name` del manifiesto o con el nombre de la carpeta de instalación; rellena el
  AppID.
- Por AppID: el manifiesto con ese ID rellena el nombre del juego.

El botón «Detectar en Steam» del asistente usa el AppID si está escrito y si no
el nombre; «Detectar motor» y la creación de la instancia también completan el
AppID si el juego está instalado mediante Steam. Los juegos no instalados por
Steam mantienen el AppID manual.
