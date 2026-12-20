# Despliegue y restauración

Objetivo: llevar `game_dir` al estado del perfil activo.

## Plan y ejecución

1. **Comprobaciones**: `game_dir` existe, el juego no está en ejecución y no
   hay un `pending.json` huérfano (si lo hay, se requiere `repair`).
2. **Estado deseado**: recorrer los mods habilitados en orden y construir
   `ruta -> (mod, archivo)`. El último gana; los conflictos se registran.
3. **Estado actual**: leer `deployed.json` y verificar que los archivos
   desplegados sigan intactos.
4. **Plan**: calcular qué quitar, agregar y actualizar. Antes de escribir
   `pending.json`, el plan se rechaza si un destino que se respaldaría tiene más
   de un enlace duro, o si todos los destinos de archivos existentes ya
   coinciden con los mods: así no se guardan como originales archivos de otro
   despliegue.
5. **Quitar**: eliminar lo que ya no corresponde y restaurar su original desde
   `state/backup/`.
6. **Agregar/actualizar**: mover a la copia de seguridad todo destino original
   no registrado; crear un enlace duro a la biblioteca y, si falla (otro disco o
   permisos), copiar.
7. **Finalizar**: escribir `deployed.json` de forma atómica, eliminar
   `pending.json` y devolver un informe.

## Garantías

- `--dry-run` muestra el plan sin tocar nada; también rechaza un plan inseguro.
- La operación es idempotente.
- Si la carpeta del juego parece haber sido desplegada por otra copia del
  gestor, `deploy` aborta antes de crear respaldos y pide verificar los archivos
  en Steam.
- `restore` quita todo lo desplegado y devuelve los originales: el juego queda
  como lo instaló Steam. Es reanudable: tras cada entrada se reescriben en
  `deployed.json` las que faltan. Si una entrada no tiene respaldo (por ejemplo
  porque una restauración interrumpida ya devolvió el original), el archivo del
  juego no se toca y un aviso pide verificar los archivos en Steam.
- Nunca se usan enlaces duros dentro de la carpeta de guardados.
- No se toca nada fuera de `deployed.json` y del respaldo, salvo mover
  originales.
- Si Steam cambia archivos originales, se detecta comparando con el respaldo y
  se informa.
- `deploy`, `restore`, `repair` y el cambio de perfil **no tocan los
  guardados**.

## Seguridad y robustez

- Toda ruta resultante se valida dentro de `game_dir`, del directorio de la
  instancia o de la biblioteca del juego.
- Se rechazan rutas con `..`, absolutas o con letra de unidad al extraer
  archivos comprimidos; también los nombres que Win32 reinterpretaría (`:`,
  caracteres de control, puntos o espacios finales, dispositivos reservados
  como `CON`/`NUL`). La misma validación se aplica en todo `safe_join` y a las
  rutas de `mod.toml` al cargar un mod.
- En la GUI, las acciones destructivas y el menú de la cabecera se deshabilitan
  mientras corre un job en segundo plano, las importaciones en cola esperan a
  que se cierren los diálogos abiertos y las acciones que llegan con un job
  activo muestran `activity.busy` en lugar de mutar el mismo estado que el
  worker.
- Nunca se borra nada fuera del directorio de la instancia, de
  `games/<game_id>/` o de lo que figure en `deployed.json`.
- Las acciones destructivas siguen este patrón: el core calcula un plan, la
  interfaz pide confirmación (por defecto **Cancelar**) y solo entonces se
  ejecuta. En la CLI la confirmación es `y/N` y se omite con `--yes`.
- Las pruebas usan `tempfile` y nunca la carpeta real del juego.

## Migraciones

Las migraciones son unidireccionales, hacen un respaldo completo antes de
empezar y registran lo que hicieron.

| Migración | Qué cambia | Respaldo |
|---|---|---|
| v1 → v2 | Guardados por perfil → conjuntos de guardados independientes | `state/backup/migration-v2-<date>/` |
| v2 → v3 | Mods de la instancia → biblioteca del juego | `state/backup/migration-v3-<date>/` |

En v2→v3, si dos instancias traen mods distintos con el mismo id, el segundo se
renombra (`<id>-<instance>`) y se corrigen las referencias de sus perfiles.
`config.toml` e `instance.toml` están en `schema = 3`.
