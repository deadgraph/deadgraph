use std::fmt;

/// Errors that stop a run. Project problems (broken files) are warnings,
/// not errors, and never appear here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Config file is missing, unreadable, or invalid.
    Config(String),
    /// Bad command line or unusable input path.
    Usage(String),
    /// No entry point could be found. Reporting would mark the whole project dead.
    NoEntries(String),
    /// Unexpected internal failure.
    Internal(String),
}

impl Error {
    /// Exit code from SPEC section 10.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Config(_) | Error::Usage(_) | Error::NoEntries(_) => 2,
            Error::Internal(_) => 3,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config(m) => write!(f, "config error: {m}"),
            Error::Usage(m) => write!(f, "usage error: {m}"),
            Error::NoEntries(m) => write!(f, "no entry points found: {m}"),
            Error::Internal(m) => write!(f, "internal error: {m}"),
        }
    }
}

impl std::error::Error for Error {}
