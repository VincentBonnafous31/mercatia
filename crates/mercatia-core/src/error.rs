//! Recoverable errors returned at the library boundary.
use std::{fmt, path::PathBuf};

#[derive(Debug)]
pub enum Error {
    InvalidCoordinate(&'static str),
    InvalidCamera(&'static str),
    InvalidGeometry(&'static str),
    InvalidData(String),
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    MissingCoverage,
    BudgetExceeded,
    StaleGeneration,
    UnknownObject(u64),
    DuplicateObject(u64),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate(s) => write!(f, "invalid coordinate: {s}"),
            Self::InvalidCamera(s) => write!(f, "invalid camera: {s}"),
            Self::InvalidGeometry(s) => write!(f, "invalid geometry: {s}"),
            Self::InvalidData(s) => write!(f, "invalid data: {s}"),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::MissingCoverage => write!(f, "no local terrain coverage"),
            Self::BudgetExceeded => write!(f, "configured resource budget exceeded"),
            Self::StaleGeneration => write!(f, "stale scene or view generation"),
            Self::UnknownObject(id) => write!(f, "unknown object {id}"),
            Self::DuplicateObject(id) => write!(f, "duplicate object {id}"),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Io { source, .. } = self {
            Some(source)
        } else {
            None
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
