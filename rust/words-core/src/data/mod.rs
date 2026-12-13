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

/// The lines of a record file that are neither blank nor `--` comments, each
/// with its 1-based line number (`ADDONS.LAT` and `UNIQUES.LAT` are read as
/// three such lines per record).
pub(crate) fn record_lines(contents: &str) -> Vec<(usize, &str)> {
    contents
        .lines()
        .enumerate()
        .map(|(idx, line): (usize, &str)| (idx + 1, line))
        .filter(|(_, line): &(usize, &str)| {
            let trimmed: &str = line.trim_start();
            !trimmed.is_empty() && !trimmed.starts_with("--")
        })
        .collect()
}
