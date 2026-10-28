//! Parsers for the shipped plain-text data files, and the in-memory tables they
//! build. Each parser reads the human-readable source (`INFLECTS.LAT`,
//! `DICTLINE.GEN`, …) directly, as decided in the port plan — the Ada binary
//! `*.GEN`/`*.SEC` cache is ignored.

pub mod addons;
pub mod dict;
pub mod inflects;
pub mod uniques;

use std::fmt;

/// An error parsing one of the data files, carrying the 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataError {
    /// Which file (for diagnostics), e.g. `"INFLECTS.LAT"`.
    pub file: &'static str,
    /// 1-based line number the error occurred on.
    pub line: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl std::error::Error for DataError {}
