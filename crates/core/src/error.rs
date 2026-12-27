//! The error type shared by the crate.
//!
//! Every error says what was being attempted and on which path, so that a message shown
//! to the user or written to the log is enough to act on.

use crate::lang;
use std::fmt;
use std::path::{Path, PathBuf};

/// What went wrong, and where.
#[derive(Debug)]
pub enum Error {
    /// A file or folder could not be read, written or listed.
    Io {
        /// What was being attempted, as a phrase that completes "could not ...".
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    /// A file was read but its contents could not be understood.
    Format {
        /// What the file is, as a phrase: "the settings file".
        what: &'static str,
        path: PathBuf,
        detail: String,
    },
    /// The file watcher could not be started.
    Watch { path: PathBuf, detail: String },
    /// An image could not be fetched from the address the user gave.
    Fetch { address: String, detail: String },
    /// An update could not be looked for, downloaded or put in place.
    Update {
        /// What was being attempted, as a phrase that completes "could not ...".
        action: &'static str,
        detail: String,
    },
}

impl Error {
    pub(crate) fn io(action: &'static str, path: &Path, source: std::io::Error) -> Self {
        Error::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io {
                action,
                path,
                source,
            } => write!(
                f,
                "{}",
                lang::problems::could_not_at(action, path.display(), source)
            ),
            Error::Format { what, path, detail } => {
                write!(
                    f,
                    "{}",
                    lang::problems::could_not_understand_at(detail, path.display(), what)
                )
            }
            Error::Watch { path, detail } => {
                write!(
                    f,
                    "{}",
                    lang::problems::could_not_watch_for_changes(detail, path.display())
                )
            }
            Error::Fetch { address, detail } => {
                write!(f, "{}", lang::problems::could_not_fetch(address, detail))
            }
            Error::Update { action, detail } => {
                write!(f, "{}", lang::problems::could_not(action, detail))
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Format { .. }
            | Error::Watch { .. }
            | Error::Fetch { .. }
            | Error::Update { .. } => None,
        }
    }
}

/// The crate's result type.
pub type Result<T> = std::result::Result<T, Error>;
