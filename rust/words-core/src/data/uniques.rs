//! Parser for `UNIQUES.LAT`, irregular whole-word forms that bypass the normal
//! stem+ending analysis.
//!
//! Each record is three lines: the headword, an inflection-plus-flags line (the
//! same morphology tokens as `INFLECTS.LAT` followed by a part kind and the five
//! dictionary flags), and the meaning. The middle line is kept verbatim in
//! [`UniqueEntry::entry_line`] for now; typed parsing of it is a later milestone,
//! and none of the milestone-1 fixtures rely on a unique.

use super::DataError;

const FILE: &str = "UNIQUES.LAT";

/// One unique-form record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniqueEntry {
    /// The whole-word headword.
    pub word: String,
    /// The inflection-plus-flags line, verbatim (typed parsing deferred).
    pub entry_line: String,
    /// The meaning text.
    pub mean: String,
}

/// Parse the whole `UNIQUES.LAT` contents.
///
/// # Errors
/// A [`DataError`] naming the line of a record that lacks one of its three
/// lines.
pub fn parse(contents: &str) -> Result<Vec<UniqueEntry>, DataError> {
    super::record_lines(contents)
        .chunks(3)
        .map(|record: &[(usize, &str)]| {
            let [(_, word), (_, entry_line), (_, mean)] = *record else {
                return Err(DataError {
                    file: FILE,
                    line: record[0].0,
                    message: format!("unique record has {} of its 3 lines", record.len()),
                });
            };
            Ok(UniqueEntry {
                word: word.trim().to_string(),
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
    fn parses_unique_record() {
        let text: &str = "\
agantur
V      3 1 PRES PASSIVE SUB 3 P  IMPERS             F  X  X  E  E
let them be treated; let it be a matter or question of;
";
        let uniques: Vec<UniqueEntry> = parse(text).expect("valid");
        assert_eq!(uniques.len(), 1);
        assert_eq!(uniques[0].word, "agantur");
        assert_eq!(
            uniques[0].mean,
            "let them be treated; let it be a matter or question of;"
        );
    }
}
