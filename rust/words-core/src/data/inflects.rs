//! Parser for `INFLECTS.LAT`, the inflection table.
//!
//! Each non-comment line is whitespace-delimited and has the shape
//! `POS <morph tokens…> <key> <size> [<ending>] <age> <freq>`, where the morph
//! tokens between the part of speech and the stem key match the field order of
//! the Ada `Quality_Record` for that part of speech. A `--` begins a comment that
//! runs to end of line; blank lines are ignored.

use super::DataError;
use crate::records::{
    AdjMorph, InflectionRecord, NounMorph, NumMorph, Quality, VerbMorph, VparMorph,
};
use crate::types::{
    Age, Case, Comparison, Decn, Frequency, Gender, Mood, Number, NumeralSort, PartOfSpeech, Tense,
    TenseVoiceMood, Voice,
};
use std::str::FromStr;

const FILE: &str = "INFLECTS.LAT";

/// Truncate a line at the first `--` comment marker.
fn strip_comment(line: &str) -> &str {
    match line.find("--") {
        Some(idx) => &line[..idx],
        None => line,
    }
}

/// A cursor over the whitespace tokens of one inflection line, with typed reads
/// that report the file/line on failure.
struct Cursor<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
    line: usize,
}

impl<'a> Cursor<'a> {
    fn new(tokens: Vec<&'a str>, line: usize) -> Self {
        Cursor {
            tokens,
            pos: 0,
            line,
        }
    }

    fn err(&self, message: String) -> DataError {
        DataError {
            file: FILE,
            line: self.line,
            message,
        }
    }

    fn next_tok(&mut self) -> Result<&'a str, DataError> {
        let tok = self
            .tokens
            .get(self.pos)
            .ok_or_else(|| self.err("unexpected end of line".to_string()))?;
        self.pos += 1;
        Ok(tok)
    }

    fn next_enum<T: FromStr>(&mut self) -> Result<T, DataError> {
        let tok = self.next_tok()?;
        tok.parse::<T>()
            .map_err(|_| self.err(format!("invalid token {tok:?}")))
    }

    fn next_u8(&mut self) -> Result<u8, DataError> {
        let tok = self.next_tok()?;
        tok.parse::<u8>()
            .map_err(|_| self.err(format!("expected integer, got {tok:?}")))
    }

    fn next_decn(&mut self) -> Result<Decn, DataError> {
        let which = self.next_u8()?;
        let var = self.next_u8()?;
        Ok(Decn::new(which, var))
    }

    fn next_noun_morph(&mut self) -> Result<NounMorph, DataError> {
        Ok(NounMorph {
            decl: self.next_decn()?,
            case: self.next_enum::<Case>()?,
            number: self.next_enum::<Number>()?,
            gender: self.next_enum::<Gender>()?,
        })
    }

    fn next_tvm(&mut self) -> Result<TenseVoiceMood, DataError> {
        Ok(TenseVoiceMood {
            tense: self.next_enum::<Tense>()?,
            voice: self.next_enum::<Voice>()?,
            mood: self.next_enum::<Mood>()?,
        })
    }
}

/// Parse the quality (morphology) portion of a line, given the part of speech.
fn parse_quality(pos: PartOfSpeech, c: &mut Cursor) -> Result<Quality, DataError> {
    let quality = match pos {
        PartOfSpeech::N => Quality::Noun(c.next_noun_morph()?),
        PartOfSpeech::Pron => Quality::Pron(c.next_noun_morph()?),
        PartOfSpeech::Pack => Quality::Pack(c.next_noun_morph()?),
        PartOfSpeech::Supine => Quality::Supine(c.next_noun_morph()?),
        PartOfSpeech::Adj => Quality::Adj(AdjMorph {
            decl: c.next_decn()?,
            case: c.next_enum::<Case>()?,
            number: c.next_enum::<Number>()?,
            gender: c.next_enum::<Gender>()?,
            comparison: c.next_enum::<Comparison>()?,
        }),
        PartOfSpeech::Num => Quality::Num(NumMorph {
            decl: c.next_decn()?,
            case: c.next_enum::<Case>()?,
            number: c.next_enum::<Number>()?,
            gender: c.next_enum::<Gender>()?,
            sort: c.next_enum::<NumeralSort>()?,
        }),
        PartOfSpeech::Adv => Quality::Adv(c.next_enum::<Comparison>()?),
        PartOfSpeech::V => Quality::Verb(VerbMorph {
            con: c.next_decn()?,
            tvm: c.next_tvm()?,
            person: c.next_u8()?,
            number: c.next_enum::<Number>()?,
        }),
        PartOfSpeech::Vpar => Quality::Vpar(VparMorph {
            con: c.next_decn()?,
            case: c.next_enum::<Case>()?,
            number: c.next_enum::<Number>()?,
            gender: c.next_enum::<Gender>()?,
            tvm: c.next_tvm()?,
        }),
        PartOfSpeech::Prep => Quality::Prep(c.next_enum::<Case>()?),
        PartOfSpeech::Conj => Quality::Conj,
        PartOfSpeech::Interj => Quality::Interj,
        PartOfSpeech::Tackon => Quality::Tackon,
        PartOfSpeech::Prefix => Quality::Prefix,
        PartOfSpeech::Suffix => Quality::Suffix,
        PartOfSpeech::X => Quality::X,
    };
    Ok(quality)
}

/// Parse a single line into an inflection record, or `None` for a blank/comment
/// line.
///
/// ```
/// use words_core::data::inflects::parse_line;
/// use words_core::types::PartOfSpeech;
///
/// let rec = parse_line("N     1 1 NOM S C  1 1 a         X A", 1).unwrap().unwrap();
/// assert_eq!(rec.qual.pos(), PartOfSpeech::N);
/// assert_eq!(rec.key, 1);
/// assert_eq!(rec.ending, "a");
///
/// assert!(parse_line("--  a comment", 2).unwrap().is_none());
/// assert!(parse_line("   ", 3).unwrap().is_none());
/// ```
pub fn parse_line(line: &str, line_no: usize) -> Result<Option<InflectionRecord>, DataError> {
    let body: &str = strip_comment(line);
    let tokens: Vec<&str> = body.split_whitespace().collect();
    if tokens.is_empty() {
        return Ok(None);
    }

    let mut c: Cursor = Cursor::new(tokens, line_no);
    let pos: PartOfSpeech = c.next_enum::<PartOfSpeech>()?;
    let qual: Quality = parse_quality(pos, &mut c)?;

    let key: u8 = c.next_u8()?;
    let size: usize = c.next_u8()? as usize;
    let ending: String = if size > 0 {
        c.next_tok()?.to_string()
    } else {
        String::new()
    };
    let age: Age = c.next_enum::<Age>()?;
    let freq: Frequency = c.next_enum::<Frequency>()?;

    Ok(Some(InflectionRecord {
        qual,
        key,
        ending,
        age,
        freq,
    }))
}

/// Parse the whole `INFLECTS.LAT` contents into inflection records.
pub fn parse(contents: &str) -> Result<Vec<InflectionRecord>, DataError> {
    let mut records: Vec<InflectionRecord> = Vec::new();
    for (idx, line) in contents.lines().enumerate() {
        if let Some(rec) = parse_line(line, idx + 1)? {
            records.push(rec);
        }
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Quality;
    use crate::types::{Mood, Tense, Voice};

    #[test]
    fn parses_noun_row() {
        let rec = parse_line("N     1 1 GEN S C  2 2 ae        X A", 1)
            .unwrap()
            .unwrap();
        match rec.qual {
            Quality::Noun(m) => {
                assert_eq!(m.decl, Decn::new(1, 1));
                assert_eq!(m.case, Case::Gen);
                assert_eq!(m.number, Number::S);
                assert_eq!(m.gender, Gender::C);
            }
            other => panic!("expected noun, got {other:?}"),
        }
        assert_eq!(rec.key, 2);
        assert_eq!(rec.ending, "ae");
        assert_eq!(rec.age, Age::X);
        assert_eq!(rec.freq, Frequency::A);
    }

    #[test]
    fn parses_verb_row() {
        let rec = parse_line("V     1 1 PRES  ACTIVE  IND  3 P  1 3 ant           X A", 1)
            .unwrap()
            .unwrap();
        match rec.qual {
            Quality::Verb(m) => {
                assert_eq!(m.con, Decn::new(1, 1));
                assert_eq!(m.tvm.tense, Tense::Pres);
                assert_eq!(m.tvm.voice, Voice::Active);
                assert_eq!(m.tvm.mood, Mood::Ind);
                assert_eq!(m.person, 3);
                assert_eq!(m.number, Number::P);
            }
            other => panic!("expected verb, got {other:?}"),
        }
        assert_eq!(rec.ending, "ant");
    }

    #[test]
    fn parses_zero_ending_adv() {
        let rec = parse_line("ADV    POS 1 0       X A", 1).unwrap().unwrap();
        assert_eq!(rec.qual, Quality::Adv(Comparison::Pos));
        assert_eq!(rec.key, 1);
        assert_eq!(rec.ending, "");
    }

    #[test]
    fn parses_whole_small_file() {
        let text = "--  header\n\nADV    POS 1 0       X A\nCONJ   1 0           X A\n";
        let recs = parse(text).unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].qual, Quality::Adv(Comparison::Pos));
        assert_eq!(recs[1].qual, Quality::Conj);
    }
}
