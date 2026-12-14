# Vista general

Gestor de mods para **Fear & Hunger 2: Termina** (Steam AppID 2171440) y otros
juegos de RPG Maker, escrito en Rust para Windows y Linux x64. Instala, ordena y
despliega mods sin modificar de forma permanente la carpeta del juego, gestiona
perfiles y conjuntos de guardados, y lanza el juego a través de Steam o
directamente (solo en Windows).

## Funciones

- **Múltiples instancias** del mismo juego, cada una con su perfil activo y su
  conjunto de guardados.
- **Biblioteca de mods por juego**: todas las instancias de un juego comparten
  los mods; juegos distintos nunca se mezclan.
- **Perfiles** con orden de prioridad, instantáneas y exportación/importación.
- **Conjuntos de guardados** independientes de los perfiles y del despliegue.
- **Importación** de `.zip`, `.7z` y `.rar`, con arrastrar y soltar en la GUI.
- **Despliegue no destructivo** con respaldos de los originales y restauración
  completa.
- **Detección de conflictos** entre mods.
- **Lanzamiento por Steam** (mantiene Steam Input y el tiempo de juego) o
  lanzamiento directo del ejecutable.
- **Definiciones de juego** para otros títulos construidos sobre el mismo
  motor.
- **Interfaz multiidioma** sin recompilar.

## Binarios

| Binario | Descripción |
|---|---|
| `fh2mm.exe` | Interfaz de línea de comandos |
| `fh2mm-gui.exe` | Interfaz gráfica (eframe/egui) |

En Linux los binarios no llevan extensión: `fh2mm` y `fh2mm-gui`.

## Requisitos

- Windows 10 u 11 de 64 bits, o Linux x64 con el juego ejecutado mediante
  Proton.
- El juego instalado (para Fear & Hunger 2: Termina, la versión de Steam).
- No se requieren privilegios de administrador: los guardados se copian entre
  el conjunto y la carpeta del juego, igual en Windows y en Linux.
- Para compilar: consulta [Desarrollo](development.md).

## Instalación e inicio rápido

No hay instalador. Extrae el paquete portátil y ejecuta `fh2mm-gui.exe`
(`fh2mm-gui` en Linux). Si existe un archivo vacío `portable.flag` junto al
ejecutable, los datos viven en `data/`; si no, en `%APPDATA%\fh2mm\` en Windows
o en `$XDG_DATA_HOME/fh2mm` (`~/.local/share/fh2mm`) en Linux.

Flujo mínimo desde la CLI:

```
fh2mm instance add --name "Termina"
fh2mm mod import C:\ruta\BetterSaves.zip
fh2mm profile add-mod better-saves
fh2mm deploy
fh2mm launch
```

En la GUI basta con arrastrar los archivos `.zip`/`.7z`/`.rar` a la ventana y
seguir el flujo de instancia, perfil, despliegue y lanzamiento.

Registros:

- Windows: `%APPDATA%\fh2mm\logs\fh2mm.log`
- Linux: `$XDG_DATA_HOME/fh2mm/logs/fh2mm.log`
- Portátil: `data/logs/fh2mm.log`

Define `RUST_LOG` (por ejemplo `RUST_LOG=fh2mm=debug`) para ajustar el nivel de
detalle.

## Conceptos

| Concepto | Qué es |
|---|---|
| **Juego** | Definición en `games/<id>.toml`: motor, raíz de contenido, ejecutable, AppID, ruta de guardados y archivos gestionados |
| **Instancia** | Una instalación concreta: su carpeta, sus perfiles, su conjunto de guardados activo y su estado de despliegue |
| **Biblioteca** | `games/<game_id>/mods/`: mods compartidos por todas las instancias de ese juego |
| **Mod** | Carpeta de la biblioteca con `mod.toml` y `files/`, con rutas relativas a la carpeta del juego |
| **Perfil** | Lista ordenada de mods con estado habilitado/deshabilitado; el último mod habilitado gana |
| **Conjunto de guardados** | Carpeta de partidas guardadas independiente de los perfiles y del despliegue |
| **Despliegue** | Llevar la carpeta del juego al estado del perfil activo, con respaldos |
| **Instantánea** | Copia guardada del estado de un perfil |

## Estado del proyecto

Implementado: instancias, perfiles, biblioteca de mods, importación de
`.zip`/`.7z`/`.rar`, despliegue, restauración, conflictos, conjuntos de
guardados, Steam, GUI, CLI, i18n, confirmaciones, selectores nativos,
instantáneas de perfil, definiciones de juego y paquetes portátiles para
Windows y Linux.

| Fase | Contenido | Estado |
|---|---|---|
| 0 | Reconocimiento del juego | Hecha |
| 1 | Espacio de trabajo, rutas, modelos y CLI básica | Hecha |
| 2 | Importación de `.zip` y `.7z` | Hecha |
| 3 | Despliegue, restauración y conflictos | Hecha |
| 4 | Guardados (reemplazados por conjuntos de guardados) | Hecha mediante la fase 10 |
| 5 | Steam: detección y lanzamiento | Hecha |
| 6 | Adaptadores (`plugins.js`) | Hecha |
| 7 | Interfaz gráfica | Hecha |
| 8 | Pulido y paquete portátil | Hecha |
| 9 | Idiomas y `lang check` | Hecha |
| 10 | Conjuntos de guardados y migración v1 | Hecha |
| 11 | Confirmaciones y selectores | Hecha |
| 12 | Perfiles: instantáneas, exportación e importación | Hecha |
| 13 | Definiciones de juego y lanzamiento dual | Hecha |

Pendiente:

- Prueba manual en un prefijo real de Proton y en X11/Wayland.
- Fuentes para chino, japonés, coreano y árabe.
- Descarga y actualización automática de mods.
- Compatibilidad con el primer Fear & Hunger.
