# Conjuntos de guardados

Los guardados son una entidad independiente de los perfiles (desde v2), así que
restaurar el juego original no recupera guardados antiguos. Cada conjunto vive
en `instances/<inst>/savesets/<id>/saves/`; la instancia guarda
`active_save_set`.

## Reglas

- **Solo las operaciones de conjuntos de guardados modifican los guardados.**
  `deploy`, `restore`, `repair` y los cambios de perfil nunca los tocan.
- Un perfil puede enlazarse a un conjunto (`save_set`), y la instancia puede
  activar `profile_switch_saves = "follow_profile"`. El valor por defecto es
  `keep`; activar `follow_profile` exige confirmar un aviso de riesgo.
- Con `follow_profile`, el diálogo de perfil nuevo permite mantener los
  guardados actuales, crear un conjunto vacío, clonar el activo o enlazar uno
  existente. Con `keep`, esa sección no se muestra.
- Enlazar o cambiar el conjunto de un perfil pide confirmación (salvo que se
  desactive en Ajustes o con «no volver a preguntar»). Si el perfil está
  activo, el cambio se aplica al momento después de un respaldo; si no, se
  aplica al activar el perfil.
- Al adoptar una instalación, los guardados existentes se copian (después de un
  respaldo) al conjunto «Original» y la carpeta del juego se sustituye de forma
  atómica.

El panel de detalle muestra quién usa un conjunto de guardados: la instancia
dueña, si es el conjunto activo copiado en la carpeta del juego y los perfiles
vinculados a él (con una nota cuando la instancia mantiene los guardados al
cambiar de perfil).

## Operaciones

Crear, clonar, renombrar, borrar (con confirmación), activar, exportar,
importar, abrir carpeta, respaldar, restaurar un respaldo y «Dejar de gestionar
guardados».

- En la GUI, crear y clonar piden solo el nombre visible y derivan el id con
  `paths::slugify`; si el nombre no produce un id válido o el id ya existe, se
  rechaza.
- La CLI mantiene ids explícitos (`saveset create <id>`, `saveset clone
  <source> <destination>`) para scripting.
- La página Guardados usa una lista de conjuntos a la izquierda y un panel de
  detalle a la derecha. Crear, clonar y renombrar abren un diálogo de nombre;
  la importación usa el selector nativo de `.zip`; cada fila de respaldo tiene
  su botón «Restaurar». Cuando se borra el conjunto seleccionado, la vista pasa
  al conjunto activo, luego al primero y luego al estado vacío.
- La exportación sugiere `instancia-perfil-conjunto-AAAAMMDD_HHMM.zip`, por
  ejemplo `fear-hunger-2-termina-default-my-run-20261204_1644.zip`. Las partes
  se convierten a minúsculas, los caracteres inválidos de Windows pasan a
  guiones y las partes vacías se omiten.

## Almacenamiento y respaldos

- Mecanismo: copia de archivos en Windows y Linux. No hay junctions ni
  symlinks.
- Antes de cambiar algo se hace un respaldo con fecha en
  `savesets/<id>/backups/<date>/`, y la operación se bloquea si el juego está
  en ejecución.
- Una instancia de Windows cuya carpeta de guardados del juego todavía es una
  junction se convierte en la primera operación de guardados: se respalda el
  enlace, se borra y el conjunto se copia a una carpeta real. Si el enlace
  apunta fuera de `savesets/<instance>/`, la operación se rechaza sin tocarlo
  (`error.unexpected_save_link`).
- Restaurar un respaldo sobrescribe el conjunto después de confirmar y guarda
  antes una copia del estado actual. Los respaldos nunca se borran
  automáticamente.
- Las escrituras son atómicas: los archivos se copian a un temporal hermano
  oculto (`.nombre.tmp-<pid>-<n>`) y se renombran sobre el destino; una
  carpeta de guardados o un conjunto se construye en un hermano oculto
  (`.saves.new-…`) y se intercambia con renombrados, dejando la copia anterior
  como `.saves.old-…` hasta borrarla. Los restos de una interrupción se reparan
  en la siguiente operación de guardados.
- Los respaldos nuevos se construyen en una carpeta oculta `.partial-<fecha>`
  dentro de `backups/` y se renombran al terminar; `backups()` y la
  restauración ignoran las entradas ocultas.
- Mientras hay un cambio de conjunto, desvinculación, adopción o restauración
  de respaldo en curso, la intención queda en
  `savesets/<instance>/.switch.json`. Si el proceso se interrumpe, la siguiente
  operación de guardados lo termina (sincroniza la carpeta del juego con el
  conjunto anterior solo cuando la fase registrada lo indica y nunca sobre un
  respaldo recién restaurado).
- Al restaurar el juego original, la confirmación indica que los guardados no
  se modifican.

Fear & Hunger 2 guarda en `www/save` y no usa Steam Cloud en la instalación
inspeccionada. Los archivos están comprimidos con LZString: el gestor solo los
copia y nunca los interpreta.
