//! Core library for fh2mm, a mod manager for Fear & Hunger 2: Termina.
//!
//! This crate never prints to the console; the CLI and the future GUI decide
//! how to present results and errors.

pub mod adapters;
pub mod archive;
pub mod config;
pub mod deploy;
pub mod error;
pub mod game;
pub mod i18n;
pub mod instance;
pub mod launch;
pub mod logging;
pub mod migrate;
pub mod modpack;
pub mod paths;
pub mod profile;
pub mod saveset;
pub mod snapshot;
pub mod steam;
pub mod transfer;
pub mod update;
mod warning;

mod clock;
mod fsutil;
mod toml_io;

pub use error::{Error, Result};
pub use warning::Warning;
