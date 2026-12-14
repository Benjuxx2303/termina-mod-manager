//! Thin command-line layer over `fh2mm-core`.

use std::path::PathBuf;

use clap::Parser;
use fh2mm_core::Error;
use fh2mm_core::paths;

mod cli;
mod commands;
mod error;
mod output;

use cli::Cli;
use commands::run;
use error::CliError;
use output::{init_translator, tf};

fn main() {
    let data_root = data_root_result();
    init_translator(data_root.as_ref().ok().map(PathBuf::as_path));

    let cli = Cli::parse();
    let result = match data_root {
        Ok(root) => run(cli, &root),
        Err(error) => Err(CliError::Core(error)),
    };

    if let Err(error) = result {
        eprintln!("{}", tf("cli.error.prefix", &[("error", error.render())]));
        std::process::exit(1);
    }
}

fn data_root_result() -> std::result::Result<PathBuf, Error> {
    let exe = std::env::current_exe().map_err(|err| Error::CurrentExe(err.to_string()))?;
    paths::data_root(&exe)
}
