//! Composite records ported from the Ada variant records: the per-part-of-speech
//! morphology ([`Quality`]) and dictionary entries ([`PartEntry`],
//! [`DictionaryEntry`]), plus the [`InflectionRecord`] and [`ParseRecord`] that
//! tie the inflection and dictionary data together.

use crate::types::{
    Age, Area, Case, Comparison, Decn, DictionaryKind, Frequency, Gender, Geo, NounKind, Number,
    NumeralSort, PartOfSpeech, PronounKind, Source, TenseVoiceMood, VerbKind,
};

/// Morphology shared by noun, pronoun, packon and supine forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NounMorph {
    /// Declension.
    pub decl: Decn,
    /// Case.
    pub case: Case,
    /// Number.
    pub number: Number,
    /// Gender.
    pub gender: Gender,
}

/// Adjective morphology (noun morphology plus degree of comparison).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AdjMorph {
    /// Declension.
    pub decl: Decn,
    /// Case.
    pub case: Case,
    /// Number.
    pub number: Number,
    /// Gender.
    pub gender: Gender,
    /// Degree of comparison.
    pub comparison: Comparison,
}

/// Numeral morphology (noun morphology plus numeral sort).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NumMorph {
    /// Declension.
    pub decl: Decn,
    /// Case.
    pub case: Case,
    /// Number.
    pub number: Number,
    /// Gender.
    pub gender: Gender,
    /// Numeral sort.
    pub sort: NumeralSort,
}

/// Verb morphology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VerbMorph {
    /// Conjugation.
    pub con: Decn,
    /// Tense, voice and mood.
    pub tvm: TenseVoiceMood,
    /// Person (0..=3).
    pub person: u8,
    /// Number.
    pub number: Number,
}

/// Verb participle morphology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VparMorph {
    /// Conjugation.
    pub con: Decn,
    /// Case.
    pub case: Case,
    /// Number.
    pub number: Number,
    /// Gender.
    pub gender: Gender,
    /// Tense, voice and mood.
    pub tvm: TenseVoiceMood,
}

/// Per-part-of-speech morphology (Ada `Quality_Record`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// Unknown / all.
    #[default]
    X,
    /// Noun.
    Noun(NounMorph),
    /// Pronoun.
    Pron(NounMorph),
    /// Packon (artificial).
    Pack(NounMorph),
    /// Adjective.
    Adj(AdjMorph),
    /// Numeral.
    Num(NumMorph),
    /// Adverb (degree only).
    Adv(Comparison),
    /// Verb.
    Verb(VerbMorph),
    /// Verb participle.
    Vpar(VparMorph),
    /// Supine.
    Supine(NounMorph),
    /// Preposition (governed case).
    Prep(Case),
    /// Conjunction.
    Conj,
    /// Interjection.
    Interj,
    /// Tackon (artificial).
    Tackon,
    /// Prefix (artificial).
    Prefix,
    /// Suffix (artificial).
    Suffix,
}

impl Quality {
    /// The part of speech this quality belongs to.
    ///
    /// ```
    /// use words_core::records::{Quality, NounMorph};
    /// use words_core::types::PartOfSpeech;
    /// assert_eq!(Quality::Noun(NounMorph::default()).pos(), PartOfSpeech::N);
    /// assert_eq!(Quality::X.pos(), PartOfSpeech::X);
    /// ```
    #[must_use]
    pub fn pos(&self) -> PartOfSpeech {
        match self {
            Quality::X => PartOfSpeech::X,
            Quality::Noun(_) => PartOfSpeech::N,
            Quality::Pron(_) => PartOfSpeech::Pron,
            Quality::Pack(_) => PartOfSpeech::Pack,
            Quality::Adj(_) => PartOfSpeech::Adj,
            Quality::Num(_) => PartOfSpeech::Num,
            Quality::Adv(_) => PartOfSpeech::Adv,
            Quality::Verb(_) => PartOfSpeech::V,
            Quality::Vpar(_) => PartOfSpeech::Vpar,
            Quality::Supine(_) => PartOfSpeech::Supine,
            Quality::Prep(_) => PartOfSpeech::Prep,
            Quality::Conj => PartOfSpeech::Conj,
            Quality::Interj => PartOfSpeech::Interj,
            Quality::Tackon => PartOfSpeech::Tackon,
            Quality::Prefix => PartOfSpeech::Prefix,
            Quality::Suffix => PartOfSpeech::Suffix,
        }
    }
}

/// One inflection-table entry (Ada `Inflection_Record`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InflectionRecord {
    /// The morphology this ending realizes.
    pub qual: Quality,
    /// Stem key (which of a dictionary entry's 4 stems this ending attaches to).
    pub key: u8,
    /// The ending text (empty for a zero-length ending).
    pub ending: String,
    /// Age.
    pub age: Age,
    /// Frequency.
    pub freq: Frequency,
}

/// Noun dictionary entry (Ada `Noun_Entry`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NounEntry {
    /// Declension.
    pub decl: Decn,
    /// Gender.
    pub gender: Gender,
    /// Noun kind.
    pub kind: NounKind,
}

/// Pronoun / packon dictionary entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PronounEntry {
    /// Declension.
    pub decl: Decn,
    /// Pronoun kind.
    pub kind: PronounKind,
}

/// Adjective dictionary entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AdjectiveEntry {
    /// Declension.
    pub decl: Decn,
    /// Degree of comparison.
    pub co: Comparison,
}

/// Numeral dictionary entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NumeralEntry {
    /// Declension.
    pub decl: Decn,
    /// Numeral sort.
    pub sort: NumeralSort,
    /// Numeral value.
    pub value: u16,
}

/// Verb dictionary entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VerbEntry {
    /// Conjugation.
    pub con: Decn,
    /// Verb kind.
    pub kind: VerbKind,
}

/// Per-part-of-speech dictionary entry data (Ada `Part_Entry`). Vpar and Supine
/// never appear as dictionary entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PartEntry {
    /// Unknown / none.
    #[default]
    X,
    /// Noun.
    Noun(NounEntry),
    /// Pronoun.
    Pron(PronounEntry),
    /// Packon.
    Pack(PronounEntry),
    /// Adjective.
    Adj(AdjectiveEntry),
    /// Numeral.
    Num(NumeralEntry),
    /// Adverb (degree only).
    Adv(Comparison),
    /// Verb.
    Verb(VerbEntry),
    /// Preposition (governed case).
    Prep(Case),
    /// Conjunction.
    Conj,
    /// Interjection.
    Interj,
    /// Tackon.
    Tackon,
    /// Prefix.
    Prefix,
    /// Suffix.
    Suffix,
}

impl PartEntry {
    /// The part of speech this entry belongs to.
    ///
    /// ```
    /// use words_core::records::{PartEntry, VerbEntry};
    /// use words_core::types::{Comparison, PartOfSpeech};
    /// assert_eq!(PartEntry::Verb(VerbEntry::default()).pos(), PartOfSpeech::V);
    /// assert_eq!(PartEntry::Adv(Comparison::Pos).pos(), PartOfSpeech::Adv);
    /// ```
    #[must_use]
    pub fn pos(&self) -> PartOfSpeech {
        match self {
            PartEntry::X => PartOfSpeech::X,
            PartEntry::Noun(_) => PartOfSpeech::N,
            PartEntry::Pron(_) => PartOfSpeech::Pron,
            PartEntry::Pack(_) => PartOfSpeech::Pack,
            PartEntry::Adj(_) => PartOfSpeech::Adj,
            PartEntry::Num(_) => PartOfSpeech::Num,
            PartEntry::Adv(_) => PartOfSpeech::Adv,
            PartEntry::Verb(_) => PartOfSpeech::V,
            PartEntry::Prep(_) => PartOfSpeech::Prep,
            PartEntry::Conj => PartOfSpeech::Conj,
            PartEntry::Interj => PartOfSpeech::Interj,
            PartEntry::Tackon => PartOfSpeech::Tackon,
            PartEntry::Prefix => PartOfSpeech::Prefix,
            PartEntry::Suffix => PartOfSpeech::Suffix,
        }
    }
}

/// The five dictionary flags (Ada `Translation_Record`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TranslationRecord {
    /// Age.
    pub age: Age,
    /// Area.
    pub area: Area,
    /// Geographic origin.
    pub geo: Geo,
    /// Frequency.
    pub freq: Frequency,
    /// Source reference.
    pub source: Source,
}

/// A dictionary entry (Ada `Dictionary_Entry`): up to four stems, the part data,
/// the flags, and the meaning text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryEntry {
    /// The (up to) four stems; an empty string means "no stem".
    pub stems: [String; 4],
    /// Part-of-speech-specific entry data.
    pub part: PartEntry,
    /// The five dictionary flags.
    pub tran: TranslationRecord,
    /// The meaning text.
    pub mean: String,
}

/// One analysis result (Ada `Parse_Record`): the stem that matched, the
/// inflection that realized it, which dictionary it came from, and the index of
/// the dictionary entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseRecord {
    /// The matched stem.
    pub stem: String,
    /// The inflection that produced the form.
    pub ir: InflectionRecord,
    /// Which dictionary the entry came from.
    pub dict_kind: DictionaryKind,
    /// Index of the dictionary entry (the Ada MNPC).
    pub mnpc: usize,
}
