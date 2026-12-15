# Desarrollo y distribución

## Compilación y comprobaciones

Requiere Rust 1.88 o posterior (edición 2024) y un compilador de C++: MSVC
Build Tools en Windows o `g++` en Linux, porque el extractor RAR compila
libunrar embebido y el backend TLS (`aws-lc-rs` de `ureq`) compila código C. En
Linux también hace falta `cmake` (`apt install cmake`; el runner
`ubuntu-latest` de GitHub ya lo incluye). En Linux, la GUI necesita
`pkg-config` y las bibliotecas de desarrollo de X11, Wayland y OpenGL
(`libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libxcb*-dev`,
`libgl1-mesa-dev`, `libegl1-mesa-dev`).

```
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
cargo build --release --workspace
```

`rust-toolchain.toml` fija el canal estable con `rustfmt` y `clippy`, y
`rust-version = "1.88"` declara la versión mínima. El flujo de integración
continua (`.github/workflows/ci.yml`) ejecuta formato, Clippy con
`-D warnings` y las pruebas en Windows y Linux, además de `cargo audit`.

## Convenciones

- Código, nombres, comentarios, registros y commits en inglés. Los textos
  visibles para el usuario solo pasan por claves de idioma (ver
  [Idiomas](languages.md)).
- Nada visible para el usuario está fijo en el código, ni en la GUI ni en la
  CLI.
- Las rutas usan `PathBuf`; en TOML/JSON siempre con `/`.
- Dependencias nuevas: justificarlas y revisar la versión en crates.io.

## Licencia

MIT. El titular es «fh2mm contributors»; el texto completo está en
[`LICENSE`](../../LICENSE). El crate `unrar` incluye el código C++ de libunrar
bajo la licencia UnRAR, que permite extraer pero no crear archivos RAR; compilar
libunrar requiere un compilador de C++ (MSVC en Windows, `g++` en Linux).

## Paquetes portátiles

Windows:

1. `cargo build --release --workspace`.
2. Copiar `fh2mm.exe`, `fh2mm-gui.exe`, `README.md` y un `portable.flag` vacío a
   `dist/TerminaModManager-windows-x64/`.
3. Comprimir esa carpeta, excluyendo cualquier directorio `data/` de pruebas.

Linux:

1. `cargo build --release --workspace`.
2. Copiar `fh2mm`, `fh2mm-gui`, `README.md` y un `portable.flag` vacío a
   `dist/TerminaModManager-linux-x64/`.
3. Comprimir con
   `tar -czf TerminaModManager-linux-x64.tar.gz TerminaModManager-linux-x64`.

El trabajo `package-linux` de CI genera ese `tar.gz` cuando se publica un tag o
se ejecuta el flujo manualmente. Los idiomas y las definiciones de juego van
embebidos y no se copian aparte.
