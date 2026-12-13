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

use std::str::FromStr;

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

impl FromStr for AddonKind {
    /// The rejected token.
    type Err = String;

    fn from_str(tok: &str) -> Result<Self, Self::Err> {
        match tok {
            "PREFIX" => Ok(AddonKind::Prefix),
            "SUFFIX" => Ok(AddonKind::Suffix),
            "TACKON" => Ok(AddonKind::Tackon),
            _ => Err(tok.to_string()),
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

/// Parse the whole `ADDONS.LAT` contents.
///
/// # Errors
/// A [`DataError`] naming the line of a record whose header is not
/// `PREFIX`/`SUFFIX`/`TACKON`, or that lacks one of its three lines.
pub fn parse(contents: &str) -> Result<Vec<AddonEntry>, DataError> {
    super::record_lines(contents)
        .chunks(3)
        .map(|record: &[(usize, &str)]| {
            let [(header_no, header), (_, entry_line), (_, mean)] = *record else {
                return Err(DataError {
                    file: FILE,
                    line: record[0].0,
                    message: format!("addon record has {} of its 3 lines", record.len()),
                });
            };
            let mut header_tokens: std::str::SplitWhitespace<'_> = header.split_whitespace();
            Ok(AddonEntry {
                kind: header_tokens
                    .next()
                    .unwrap_or("")
                    .parse::<AddonKind>()
                    .map_err(|tok: String| DataError {
                        file: FILE,
                        line: header_no,
                        message: format!("expected PREFIX/SUFFIX/TACKON, got {tok:?}"),
                    })?,
                text: header_tokens.next().unwrap_or("").to_string(),
                // A suffix header may carry a connect character as a further token.
                connect: header_tokens.next().unwrap_or("").to_string(),
                entry_line: entry_line.trim().to_string(),
                mean: mean.trim().to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_que_tackon() {
        let text: &str = "\
--  comment
TACKON que
X
-que = and (enclitic, translated before attached word); completes plerus/uter;
TACKON ne
X
-ne = is it not that (enclitic); or ...(introduces a question or alternative);
";
        let addons: Vec<AddonEntry> = parse(text).expect("valid");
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
