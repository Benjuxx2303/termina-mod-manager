# Development and distribution

## Build and checks

Requires Rust 1.88 or later (edition 2024) and a C++ compiler: MSVC Build Tools
on Windows or `g++` on Linux, because the RAR extractor compiles embedded
libunrar and the TLS backend (`aws-lc-rs` from `ureq`) compiles C code. Both
also need `cmake` on Linux (`apt install cmake`; GitHub's `ubuntu-latest` runner
includes it). On Linux, the GUI needs `pkg-config` and the X11, Wayland and
OpenGL development libraries (`libxkbcommon-dev`, `libwayland-dev`,
`libx11-dev`, `libxcb*-dev`, `libgl1-mesa-dev`, `libegl1-mesa-dev`).

```
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
cargo build --release --workspace
```

`rust-toolchain.toml` pins the stable channel with `rustfmt` and `clippy`, and
`rust-version = "1.88"` declares the minimum version. The continuous
integration flow (`.github/workflows/ci.yml`) runs formatting, Clippy with
`-D warnings` and the tests on Windows and Linux, plus `cargo audit`.

## Conventions

- Code, names, comments, logs and commits in English. User-visible texts only
  through language keys (see [Languages](languages.md)).
- Nothing user-visible is hardcoded, neither in the GUI nor in the CLI.
- Paths use `PathBuf`; in TOML/JSON always with `/`.
- New dependencies: justify them and check the version on crates.io.

## License

MIT. The holder is "fh2mm contributors"; the full text is in
[`LICENSE`](../../LICENSE). The `unrar` crate includes the libunrar C++ code under
the UnRAR license, which allows extracting but not creating RAR archives;
compiling libunrar requires a C++ compiler (MSVC on Windows, `g++` on Linux).

## Portable packages

Windows:

1. `cargo build --release --workspace`.
2. Copy `fh2mm.exe`, `fh2mm-gui.exe`, `README.md` and an empty
   `portable.flag` to `dist/TerminaModManager-windows-x64/`.
3. Compress that folder, excluding any test `data/` directory.

Linux:

1. `cargo build --release --workspace`.
2. Copy `fh2mm`, `fh2mm-gui`, `README.md` and an empty `portable.flag` to
   `dist/TerminaModManager-linux-x64/`.
3. Compress with
   `tar -czf TerminaModManager-linux-x64.tar.gz TerminaModManager-linux-x64`.

The CI `package-linux` job generates that `tar.gz` when a tag is published or
the workflow is run manually. Languages and game definitions are embedded and
are not copied separately.
