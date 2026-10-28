//! Parser for `ADDONS.LAT`, the prefixes, suffixes and enclitic tackons.
//!
//! Each record is three non-comment lines: a header `KIND text` (where `KIND` is
//! `PREFIX`, `SUFFIX` or `TACKON` and `text` is the affix, plus an optional
//! connect character for suffixes), an entry-fields line, and the meaning.
//!
//! The entry-fields line (part-of-speech conversion for suffixes, the attached
//! part for tackons) is kept verbatim in [`AddonEntry::entry_line`] for now;
//! typed parsing of it, and the morphological *application* of prefixes/suffixes,
//! belong to a later milestone. The text and meaning parsed here are enough to
//! drive enclitic (`-que`/`-ne`/`-ve`) handling and tackon output.

use super::DataError;

const FILE: &str = "ADDONS.LAT";

/// Which kind of addon a record is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddonKind {
    /// A prefix (added to the front of a stem).
    Prefix,
    /// A suffix (added to the end of a stem, before inflection).
    Suffix,
    /// A tackon / enclitic (added after inflection, e.g. `-que`).
    Tackon,
}

impl AddonKind {
    fn from_token(tok: &str) -> Option<Self> {
        match tok {
            "PREFIX" => Some(AddonKind::Prefix),
            "SUFFIX" => Some(AddonKind::Suffix),
            "TACKON" => Some(AddonKind::Tackon),
            _ => None,
        }
    }
}

/// One addon record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonEntry {
    /// Prefix, suffix or tackon.
    pub kind: AddonKind,
    /// The affix text (for a suffix, without the optional connect character).
    pub text: String,
    /// The optional connect character on a suffix header (empty otherwise).
    pub connect: String,
    /// The entry-fields line, verbatim (typed parsing deferred).
    pub entry_line: String,
    /// The meaning text.
    pub mean: String,
}

/// Is this line a comment or blank (to be skipped)?
fn is_skippable(line: &str) -> bool {
    let trimmed: &str = line.trim_start();
    trimmed.is_empty() || trimmed.starts_with("--")
}

/// Parse the whole `ADDONS.LAT` contents.
pub fn parse(contents: &str) -> Result<Vec<AddonEntry>, DataError> {
    // Keep line numbers for diagnostics while dropping comments/blanks.
    let meaningful: Vec<(usize, &str)> = contents
        .lines()
        .enumerate()
        .map(|(idx, line)| (idx + 1, line))
        .filter(|(_, line)| !is_skippable(line))
        .collect();

    let mut entries: Vec<AddonEntry> = Vec::new();
    let mut i: usize = 0;
    while i < meaningful.len() {
        let (header_no, header) = meaningful[i];
        let mut header_tokens = header.split_whitespace();
        let kind_tok: &str = header_tokens.next().ok_or_else(|| DataError {
            file: FILE,
            line: header_no,
            message: "empty header line".to_string(),
        })?;
        let kind: AddonKind = AddonKind::from_token(kind_tok).ok_or_else(|| DataError {
            file: FILE,
            line: header_no,
            message: format!("expected PREFIX/SUFFIX/TACKON, got {kind_tok:?}"),
        })?;
        let text: String = header_tokens.next().unwrap_or("").to_string();
        // A suffix header may carry a connect character as a further token.
        let connect: String = header_tokens.next().unwrap_or("").to_string();

        let (_, entry_line) = *meaningful.get(i + 1).ok_or_else(|| DataError {
            file: FILE,
            line: header_no,
            message: "addon record missing entry-fields line".to_string(),
        })?;
        let (_, mean) = *meaningful.get(i + 2).ok_or_else(|| DataError {
            file: FILE,
            line: header_no,
            message: "addon record missing meaning line".to_string(),
        })?;

        entries.push(AddonEntry {
            kind,
            text,
            connect,
            entry_line: entry_line.trim().to_string(),
            mean: mean.trim().to_string(),
        });
        i += 3;
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_que_tackon() {
        let text = "\
--  comment
TACKON que
X
-que = and (enclitic, translated before attached word); completes plerus/uter;
TACKON ne
X
-ne = is it not that (enclitic); or ...(introduces a question or alternative);
";
        let addons = parse(text).unwrap();
        assert_eq!(addons.len(), 2);
        assert_eq!(addons[0].kind, AddonKind::Tackon);
        assert_eq!(addons[0].text, "que");
        assert_eq!(
            addons[0].mean,
            "-que = and (enclitic, translated before attached word); completes plerus/uter;"
        );
        assert_eq!(addons[1].text, "ne");
    }
}
