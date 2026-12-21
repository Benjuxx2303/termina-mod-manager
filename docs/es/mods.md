# Mods

Los mods se guardan una sola vez por juego en `games/<game_id>/mods/<mod_id>/`.
Todas las instancias de ese juego comparten la biblioteca; juegos distintos
nunca lo hacen. Borrar un mod lo quita de la biblioteca y de los perfiles de
todas las instancias del juego, pero los archivos ya desplegados siguen en el
juego hasta el próximo despliegue.

## Importación

1. Copiar el archivo original a `games/<game>/downloads/`.
2. Extraer a `games/<game>/tmp/` (`.zip` con `zip`, `.7z` con `sevenz-rust2`,
   `.rar` con `unrar`).
3. Rechazar entradas con `..`, rutas absolutas o letra de unidad (zip-slip), y
   nombres que Win32 reinterpretaría (`:`, caracteres de control, puntos o
   espacios finales, dispositivos reservados como `CON` o `NUL`, también
   `NUL.txt`). Las barras invertidas se tratan como separadores en todas las
   plataformas. Para `.rar` también se rechazan enlaces (simbólicos o de
   reparse), archivos cifrados y archivos multivolumen.
4. Detectar la raíz del mod: quitar una carpeta superior redundante y agregar
   `content_root` cuando falta (por ejemplo `js/...` → `www/js/...`).
5. Los mods que solo contienen `.js` se marcan `kind = "plugin"` y se colocan
   bajo `<content_root>/js/plugins/`.
6. Los archivos que no pertenecen al juego (README, LICENSE, capturas) van a
   `extra/`.
7. La CLI permite corregir el prefijo con `--prefix`; la GUI aplica la
   heurística.
8. Escribir `mod.toml`, mover todo a `files/` y calcular los hashes con
   `blake3`.

## Conflictos

Hay un conflicto cuando dos o más mods habilitados proporcionan la misma ruta.
La interfaz muestra una tabla con ruta, ganador y perdedores por nombre visible
del mod, un buscador, contadores por mod (al pulsar uno se filtra) y una marca
para los archivos compartidos gestionados. Gana el último mod en el orden del
perfil.

## Archivos gestionados y adaptadores

`www/js/plugins.js` no se sobrescribe: el adaptador lee el original (o la copia
de respaldo), fusiona las entradas de los mods y genera el archivo. El original
se guarda en `state/adapters.json` para poder restaurarlo.

El otro archivo gestionado (`www/index.html`) todavía se trata como un
conflicto normal.

Consulta [Despliegue](deployment.md) para saber cómo llegan los mods
habilitados a la carpeta del juego.
