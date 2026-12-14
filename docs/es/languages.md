# Idiomas

- Los textos van embebidos en `assets/lang/<code>.toml` con `[meta]` y
  `[strings]`.
- Embebidos: `es` (referencia completa), `en`, `pt-BR` y `ru` (los dos últimos
  sin revisar).
- El usuario puede agregar o reemplazar catálogos en `<data>/lang/`.
- Una clave faltante cae al inglés; si tampoco está, se muestra la clave. El
  programa nunca se detiene.
- El core no contiene texto para personas; los errores se traducen con claves
  `error.<variant>`. Los registros están en inglés.
- Idioma inicial: el del sistema (`sys-locale`). Se cambia en Ajustes y se
  guarda en `config.toml`.
- `fh2mm lang check <code>` lista las claves faltantes o sobrantes respecto de
  `es`. Una prueba automática exige que `en` contenga todas las claves de `es`.
- Cada clave nueva se agrega en `es` y en `en`.
