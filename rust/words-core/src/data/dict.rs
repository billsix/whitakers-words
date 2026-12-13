//! Parser for `DICTLINE.GEN`, the dictionary.
//!
//! Each line is fixed-column: four 19-character left-justified stem fields
//! (columns 1–19, 20–38, 39–57, 58–76), then the part-of-speech code beginning at
//! column 77. After the POS code come the part-specific entry fields, then the
//! five single-letter translation flags (age, area, geo, frequency, source), then
//! the meaning text to end of line. Lines are ASCII.

use super::DataError;
use crate::records::{
    AdjectiveEntry, DictionaryEntry, NounEntry, NumeralEntry, PartEntry, PronounEntry,
    TranslationRecord, VerbEntry,
};
use crate::types::{
    Age, Area, Case, Comparison, Decn, Frequency, Gender, Geo, NounKind, NumeralSort, PartOfSpeech,
    PronounKind, Source, VerbKind,
};
use std::str::FromStr;

const FILE: &str = "DICTLINE.GEN";
const STEM_WIDTH: usize = 19;
const POS_COL: usize = 76; // 0-based index of column 77

/// A cursor over a line suffix that tracks its byte offset, so that after the
/// fixed leading tokens are consumed the remaining text (the meaning) can be
/// taken verbatim.
struct Cursor<'a> {
    text: &'a str,
    pos: usize,
    line: usize,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str, line: usize) -> Self {
        Cursor { text, pos: 0, line }
    }

    fn err(&self, message: String) -> DataError {
        DataError {
            file: FILE,
            line: self.line,
            message,
        }
    }

    /// Read the next whitespace-delimited token, advancing past it.
    fn next_tok(&mut self) -> Result<&'a str, DataError> {
        let bytes: &[u8] = self.text.as_bytes();
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        let start: usize = self.pos;
        while self.pos < bytes.len() && !bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(self.err("unexpected end of line".to_string()));
        }
        Ok(&self.text[start..self.pos])
    }

    fn next_enum<T: FromStr>(&mut self) -> Result<T, DataError> {
        let tok: &str = self.next_tok()?;
        tok.parse::<T>()
            .map_err(|_| self.err(format!("invalid token {tok:?}")))
    }

    fn next_int<T: FromStr>(&mut self) -> Result<T, DataError> {
        let tok: &str = self.next_tok()?;
        tok.parse::<T>()
            .map_err(|_| self.err(format!("expected integer, got {tok:?}")))
    }

    fn next_decn(&mut self) -> Result<Decn, DataError> {
        Ok(Decn::new(self.next_int::<u8>()?, self.next_int::<u8>()?))
    }

    /// The remaining text from the current position, trimmed of surrounding
    /// whitespace — the meaning.
    fn rest(&self) -> &'a str {
        self.text[self.pos..].trim()
    }
}

/// Parse the part-specific entry fields for a part of speech (the Ada
/// `Part_Entry_IO.Get`).
fn parse_part(pos: PartOfSpeech, c: &mut Cursor<'_>) -> Result<PartEntry, DataError> {
    Ok(match pos {
        PartOfSpeech::N => PartEntry::Noun(NounEntry {
            decl: c.next_decn()?,
            gender: c.next_enum::<Gender>()?,
            kind: c.next_enum::<NounKind>()?,
        }),
        PartOfSpeech::Pron => PartEntry::Pron(PronounEntry {
            decl: c.next_decn()?,
            kind: c.next_enum::<PronounKind>()?,
        }),
        PartOfSpeech::Pack => PartEntry::Pack(PronounEntry {
            decl: c.next_decn()?,
            kind: c.next_enum::<PronounKind>()?,
        }),
        PartOfSpeech::Adj => PartEntry::Adj(AdjectiveEntry {
            decl: c.next_decn()?,
            co: c.next_enum::<Comparison>()?,
        }),
        PartOfSpeech::Num => PartEntry::Num(NumeralEntry {
            decl: c.next_decn()?,
            sort: c.next_enum::<NumeralSort>()?,
            value: c.next_int::<u16>()?,
        }),
        PartOfSpeech::Adv => PartEntry::Adv(c.next_enum::<Comparison>()?),
        PartOfSpeech::V => PartEntry::Verb(VerbEntry {
            con: c.next_decn()?,
            kind: c.next_enum::<VerbKind>()?,
        }),
        PartOfSpeech::Prep => PartEntry::Prep(c.next_enum::<Case>()?),
        PartOfSpeech::Conj => PartEntry::Conj,
        PartOfSpeech::Interj => PartEntry::Interj,
        PartOfSpeech::Tackon => PartEntry::Tackon,
        PartOfSpeech::Prefix => PartEntry::Prefix,
        PartOfSpeech::Suffix => PartEntry::Suffix,
        // Vpar and Supine never appear as dictionary entries.
        PartOfSpeech::Vpar | PartOfSpeech::Supine | PartOfSpeech::X => PartEntry::X,
    })
}

/// Parse a single dictionary line, or `None` for a blank line.
///
/// # Errors
/// A [`DataError`] naming the line when it is too short to hold the stems and
/// part of speech, or a field is missing or invalid.
///
/// ```
/// use words_core::data::dict::parse_line;
/// use words_core::records::PartEntry;
/// use words_core::types::{Gender, NounKind, Decn};
///
/// let line: &str = "vir                vir                                                      N      2 3 M P          X X X A X man; husband; hero;";
/// let e: words_core::records::DictionaryEntry =
///     parse_line(line, 1).expect("valid").expect("an entry");
/// assert_eq!(e.stems[0], "vir");
/// assert_eq!(e.stems[1], "vir");
/// assert_eq!(e.stems[2], "");
/// match e.part {
///     PartEntry::Noun(n) => {
///         assert_eq!(n.decl, Decn::new(2, 3));
///         assert_eq!(n.gender, Gender::M);
///         assert_eq!(n.kind, NounKind::P);
///     }
///     other => panic!("{other:?}"),
/// }
/// assert_eq!(e.mean, "man; husband; hero;");
/// ```
pub fn parse_line(line: &str, line_no: usize) -> Result<Option<DictionaryEntry>, DataError> {
    Ok(parse_line_with_offset(line, line_no)?.map(|(entry, _)| entry))
}

/// Parse one line, also returning the byte offset in `line` of the character just
/// after the Source flag token (the Ada `L` after the last flag `Get`).
fn parse_line_with_offset(
    line: &str,
    line_no: usize,
) -> Result<Option<(DictionaryEntry, usize)>, DataError> {
    if line.trim().is_empty() {
        return Ok(None);
    }
    if line.len() <= POS_COL {
        return Err(DataError {
            file: FILE,
            line: line_no,
            message: format!("line too short ({} chars) to hold stems + POS", line.len()),
        });
    }

    let stem = |n: usize| -> String {
        let start: usize = n * STEM_WIDTH;
        line[start..start + STEM_WIDTH].trim().to_string()
    };

    // The fields are read in line order: struct and tuple expressions evaluate
    // their fields in the order written.
    let mut c: Cursor<'_> = Cursor::new(&line[POS_COL..], line_no);
    Ok(Some((
        DictionaryEntry {
            stems: [stem(0), stem(1), stem(2), stem(3)],
            part: parse_part(c.next_enum::<PartOfSpeech>()?, &mut c)?,
            tran: TranslationRecord {
                age: c.next_enum::<Age>()?,
                area: c.next_enum::<Area>()?,
                geo: c.next_enum::<Geo>()?,
                freq: c.next_enum::<Frequency>()?,
                source: c.next_enum::<Source>()?,
            },
            mean: c.rest().to_string(),
        },
        POS_COL + c.pos,
    )))
}

/// Parse the whole `DICTLINE.GEN` contents into dictionary entries, preserving
/// file order (the Ada MNPC is a 1-based index into this sequence).
///
/// # Errors
/// The first line's [`DataError`], as [`parse_line`] reports it.
pub fn parse(contents: &str) -> Result<Vec<DictionaryEntry>, DataError> {
    contents
        .lines()
        .enumerate()
        .filter_map(|(idx, line): (usize, &str)| parse_line(line, idx + 1).transpose())
        .collect()
}

/// The width of the Ada `Meaning_Type` (`Max_Meaning_Size`).
pub const MAX_MEANING_SIZE: usize = 80;

/// Parse `DICTLINE.GEN` and also return, per entry, the meaning exactly as the
/// Ada tools hold it in `De.Mean`: `Head (S (L + 2 .. Last), 80)` where `L` ends
/// the Source flag and `Last` ends the line *including* its trailing CR (the file
/// is CRLF and the Ada reads it with `Text_Translation=No`). Unlike
/// [`DictionaryEntry::mean`] this keeps the CR and any extra leading spaces, is cut
/// to 80 bytes, and is not padded. The English word extractor depends on those
/// details, because it keys on the last character of the meaning.
///
/// # Errors
/// The first line's [`DataError`], as [`parse_line`] reports it.
///
/// ```
/// use words_core::data::dict::parse_with_ada_meanings;
/// use words_core::records::DictionaryEntry;
/// let line: &str = "multo                                                                       ADV    POS              X X X D X much, by much;\r\n";
/// let (entries, means): (Vec<DictionaryEntry>, Vec<String>) =
///     parse_with_ada_meanings(line).expect("valid");
/// assert_eq!(entries[0].mean, "much, by much;");
/// assert_eq!(means[0], "much, by much;\r");
/// ```
pub fn parse_with_ada_meanings(
    contents: &str,
) -> Result<(Vec<DictionaryEntry>, Vec<String>), DataError> {
    let mut entries: Vec<DictionaryEntry> = Vec::new();
    let mut means: Vec<String> = Vec::new();
    for (idx, raw) in contents.split_terminator('\n').enumerate() {
        let line: &str = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some((entry, after_source)) = parse_line_with_offset(line, idx + 1)? {
            let start: usize = (after_source + 1).min(raw.len());
            let end: usize = (start + MAX_MEANING_SIZE).min(raw.len());
            means.push(String::from_utf8_lossy(&raw.as_bytes()[start..end]).into_owned());
            entries.push(entry);
        }
    }
    Ok((entries, means))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::PartEntry;

    #[test]
    fn parses_verb_with_four_stems() {
        let line: &str = "vir                vir                viru               zzz                V      2 1 X            X X X B X be green or verdant;";
        let e: DictionaryEntry = parse_line(line, 1).expect("valid").expect("an entry");
        assert_eq!(e.stems, ["vir", "vir", "viru", "zzz"]);
        match e.part {
            PartEntry::Verb(v) => {
                assert_eq!(v.con, Decn::new(2, 1));
                assert_eq!(v.kind, VerbKind::X);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(e.tran.freq, Frequency::B);
        assert_eq!(e.mean, "be green or verdant;");
    }

    #[test]
    fn parses_adv() {
        let line: &str = "multo                                                                       ADV    POS              X X X D X much, by much;";
        let e: DictionaryEntry = parse_line(line, 1).expect("valid").expect("an entry");
        assert_eq!(e.stems[0], "multo");
        assert_eq!(e.part, PartEntry::Adv(Comparison::Pos));
        assert_eq!(e.tran.freq, Frequency::D);
        assert_eq!(e.mean, "much, by much;");
    }

    #[test]
    fn preserves_pipe_in_meaning() {
        let line: &str = "virtus             virtut                                                   N      3 1 F T          E E X C R |army; host;";
        let e: DictionaryEntry = parse_line(line, 1).expect("valid").expect("an entry");
        assert_eq!(e.mean, "|army; host;");
        assert_eq!(e.tran.area, Area::E);
    }
}
