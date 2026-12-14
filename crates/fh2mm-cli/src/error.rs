//! Typed CLI errors.

use fh2mm_core::Error;

use crate::output::tr;

pub(crate) enum CliError {
    Core(Error),
    Message(String),
}

impl From<Error> for CliError {
    fn from(error: Error) -> Self {
        Self::Core(error)
    }
}

impl CliError {
    pub(crate) fn render(&self) -> String {
        match self {
            Self::Core(error) => tr().error_message(error),
            Self::Message(message) => message.clone(),
        }
    }
}

pub(crate) type Result<T> = std::result::Result<T, CliError>;
