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

fn is_skippable(line: &str) -> bool {
    let trimmed: &str = line.trim_start();
    trimmed.is_empty() || trimmed.starts_with("--")
}

/// Parse the whole `UNIQUES.LAT` contents.
pub fn parse(contents: &str) -> Result<Vec<UniqueEntry>, DataError> {
    let meaningful: Vec<(usize, &str)> = contents
        .lines()
        .enumerate()
        .map(|(idx, line)| (idx + 1, line))
        .filter(|(_, line)| !is_skippable(line))
        .collect();

    let mut entries: Vec<UniqueEntry> = Vec::new();
    let mut i: usize = 0;
    while i < meaningful.len() {
        let (word_no, word) = meaningful[i];
        let (_, entry_line) = *meaningful.get(i + 1).ok_or_else(|| DataError {
            file: FILE,
            line: word_no,
            message: "unique record missing inflection line".to_string(),
        })?;
        let (_, mean) = *meaningful.get(i + 2).ok_or_else(|| DataError {
            file: FILE,
            line: word_no,
            message: "unique record missing meaning line".to_string(),
        })?;

        entries.push(UniqueEntry {
            word: word.trim().to_string(),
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
    fn parses_unique_record() {
        let text = "\
agantur
V      3 1 PRES PASSIVE SUB 3 P  IMPERS             F  X  X  E  E
let them be treated; let it be a matter or question of;
";
        let uniques = parse(text).unwrap();
        assert_eq!(uniques.len(), 1);
        assert_eq!(uniques[0].word, "agantur");
        assert_eq!(
            uniques[0].mean,
            "let them be treated; let it be a matter or question of;"
        );
    }
}
