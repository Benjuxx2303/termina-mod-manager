# Languages

- Texts are embedded in `assets/lang/<code>.toml` with `[meta]` and
  `[strings]`.
- Embedded: `es` (complete reference), `en`, `pt-BR` and `ru` (the last two
  unreviewed).
- The user can add or replace catalogs in `<data>/lang/`.
- A missing key falls back to English; if that is missing too, the key is
  shown. The program never stops.
- The core contains no human-facing text; errors are translated with
  `error.<variant>` keys. Logs are in English.
- Initial language: the system language (`sys-locale`). It is changed in
  Settings and stored in `config.toml`.
- `fh2mm lang check <code>` lists missing or extra keys compared with `es`. An
  automated test requires `en` to contain every key from `es`.
- Every new key is added in both `es` and `en`.
