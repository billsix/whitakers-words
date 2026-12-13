//! The morphology and dictionary data model, ported from the Ada packages
//! `latin_utils-inflections_package.ads` and `latin_utils-dictionary_package.ads`.
//!
//! Every enum's first variant is `X` (all / none / unknown), matching the Ada
//! source; output formatting and inflection matching both rely on it. The
//! [`Display`] impls emit the exact token the Ada `Enumeration_IO.Put` writes
//! (the variant name upper-cased), and [`FromStr`](std::str::FromStr) parses
//! those same tokens, so the enums round-trip through the text data files.
//!
//! Every enum gets the same generated methods; with [`Case`] as the example:
//!
//! ```
//! use words_core::types::{Case, Mood, ParseEnumError, Tense, Voice};
//!
//! // The first variant is `X` and is the default.
//! assert_eq!(Case::default(), Case::X);
//!
//! // `token`, `Display` and `FromStr` agree on the Ada token, for every variant.
//! for tok in ["X", "NOM", "VOC", "GEN", "LOC", "DAT", "ABL", "ACC"] {
//!     let case: Case = tok.parse().expect("a Case token");
//!     assert_eq!((case.token(), case.to_string().as_str()), (tok, tok));
//! }
//! assert_eq!(
//!     (Tense::Pres.token(), Voice::Active.token(), Mood::Imp.token()),
//!     ("PRES", "ACTIVE", "IMP")
//! );
//!
//! // `ord` is the position in the Ada declaration, which the Ada `<` compares.
//! assert_eq!((Case::X.ord(), Case::Nom.ord(), Case::Acc.ord()), (0, 1, 7));
//!
//! // An unknown token names the enum and the token.
//! let err: ParseEnumError = "ZZZ".parse::<Case>().expect_err("not a Case token");
//! assert_eq!((err.kind, err.token.as_str()), ("Case", "ZZZ"));
//! assert_eq!(err.to_string(), "invalid Case token \"ZZZ\"");
//! ```

use std::fmt;
use std::str::FromStr;

/// Error returned when a token does not name any variant of a Latin enum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseEnumError {
    /// The enum type that failed to parse (for diagnostics).
    pub kind: &'static str,
    /// The offending token.
    pub token: String,
}

impl fmt::Display for ParseEnumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {} token {:?}", self.kind, self.token)
    }
}

impl std::error::Error for ParseEnumError {}

/// Define a single-token Latin enum with `Display` (emits the Ada token) and
/// `FromStr` (parses it). The first variant listed is the `Default`.
macro_rules! latin_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $first:ident => $first_tok:literal $(, $variant:ident => $tok:literal)* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum $name {
            #[doc = "all / none / unknown"]
            #[default]
            $first,
            $(
                #[doc = concat!("The Ada `", $tok, "`.")]
                $variant,
            )*
        }

        impl $name {
            /// The Ada `Enumeration_IO` token for this value (example in the
            /// [module docs](crate::types)).
            #[must_use]
            pub const fn token(self) -> &'static str {
                match self {
                    $name::$first => $first_tok,
                    $($name::$variant => $tok,)*
                }
            }

            /// The 0-based position in the Ada declaration order, used to
            /// reproduce the Ada enum orderings (`<`, `<=`) that drive sorting
            /// (example in the [module docs](crate::types)).
            #[must_use]
            pub const fn ord(self) -> u8 {
                self as u8
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.token())
            }
        }

        impl FromStr for $name {
            type Err = ParseEnumError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $first_tok => Ok($name::$first),
                    $($tok => Ok($name::$variant),)*
                    other => Err(ParseEnumError {
                        kind: stringify!($name),
                        token: other.to_string(),
                    }),
                }
            }
        }
    };
}

latin_enum! {
    /// Part of speech. `Pack`, `Tackon`, `Prefix`, `Suffix` are artificial
    /// categories the engine uses internally.
    ///
    /// ```
    /// use words_core::types::PartOfSpeech;
    /// assert_eq!("ADJ".parse::<PartOfSpeech>(), Ok(PartOfSpeech::Adj));
    /// assert_eq!(PartOfSpeech::V.to_string(), "V");
    /// assert_eq!(PartOfSpeech::Tackon.token(), "TACKON");
    /// ```
    PartOfSpeech {
        X => "X",
        N => "N",
        Pron => "PRON",
        Pack => "PACK",
        Adj => "ADJ",
        Num => "NUM",
        Adv => "ADV",
        V => "V",
        Vpar => "VPAR",
        Supine => "SUPINE",
        Prep => "PREP",
        Conj => "CONJ",
        Interj => "INTERJ",
        Tackon => "TACKON",
        Prefix => "PREFIX",
        Suffix => "SUFFIX",
    }
}

latin_enum! {
    /// Grammatical gender. `C` = common (masculine and/or feminine).
    Gender {
        X => "X",
        M => "M",
        F => "F",
        N => "N",
        C => "C",
    }
}

latin_enum! {
    /// Grammatical case.
    ///
    /// ```
    /// use words_core::types::Case;
    /// assert_eq!("NOM".parse::<Case>(), Ok(Case::Nom));
    /// ```
    Case {
        X => "X",
        Nom => "NOM",
        Voc => "VOC",
        Gen => "GEN",
        Loc => "LOC",
        Dat => "DAT",
        Abl => "ABL",
        Acc => "ACC",
    }
}

latin_enum! {
    /// Grammatical number (singular / plural).
    Number {
        X => "X",
        S => "S",
        P => "P",
    }
}

latin_enum! {
    /// Degree of comparison.
    Comparison {
        X => "X",
        Pos => "POS",
        Comp => "COMP",
        Super => "SUPER",
    }
}

latin_enum! {
    /// Numeral sort.
    NumeralSort {
        X => "X",
        Card => "CARD",
        Ord => "ORD",
        Dist => "DIST",
        Adverb => "ADVERB",
    }
}

latin_enum! {
    /// Verb tense.
    Tense {
        X => "X",
        Pres => "PRES",
        Impf => "IMPF",
        Fut => "FUT",
        Perf => "PERF",
        Plup => "PLUP",
        Futp => "FUTP",
    }
}

latin_enum! {
    /// Verb voice.
    Voice {
        X => "X",
        Active => "ACTIVE",
        Passive => "PASSIVE",
    }
}

latin_enum! {
    /// Verb mood.
    Mood {
        X => "X",
        Ind => "IND",
        Sub => "SUB",
        Imp => "IMP",
        Inf => "INF",
        Ppl => "PPL",
    }
}

latin_enum! {
    /// Noun kind (semantic sub-classification).
    NounKind {
        X => "X",
        S => "S",
        M => "M",
        A => "A",
        G => "G",
        N => "N",
        P => "P",
        T => "T",
        L => "L",
        W => "W",
    }
}

latin_enum! {
    /// Pronoun kind.
    PronounKind {
        X => "X",
        Pers => "PERS",
        Rel => "REL",
        Reflex => "REFLEX",
        Demons => "DEMONS",
        Interr => "INTERR",
        Indef => "INDEF",
        Adject => "ADJECT",
    }
}

latin_enum! {
    /// Verb kind.
    VerbKind {
        X => "X",
        ToBe => "TO_BE",
        ToBeing => "TO_BEING",
        Gen => "GEN",
        Dat => "DAT",
        Abl => "ABL",
        Trans => "TRANS",
        Intrans => "INTRANS",
        Impers => "IMPERS",
        Dep => "DEP",
        Semidep => "SEMIDEP",
        Perfdef => "PERFDEF",
    }
}

latin_enum! {
    /// Age / era of use.
    Age {
        X => "X",
        A => "A",
        B => "B",
        C => "C",
        D => "D",
        E => "E",
        F => "F",
        G => "G",
        H => "H",
    }
}

latin_enum! {
    /// Frequency of use.
    Frequency {
        X => "X",
        A => "A",
        B => "B",
        C => "C",
        D => "D",
        E => "E",
        F => "F",
        I => "I",
        M => "M",
        N => "N",
    }
}

latin_enum! {
    /// Which dictionary a parse came from.
    DictionaryKind {
        X => "X",
        Addons => "ADDONS",
        Xxx => "XXX",
        Yyy => "YYY",
        Nnn => "NNN",
        Rrr => "RRR",
        Ppp => "PPP",
        General => "GENERAL",
        Special => "SPECIAL",
        Local => "LOCAL",
        Unique => "UNIQUE",
    }
}

latin_enum! {
    /// Subject area a dictionary entry belongs to.
    Area {
        X => "X",
        A => "A",
        B => "B",
        D => "D",
        E => "E",
        G => "G",
        L => "L",
        P => "P",
        S => "S",
        T => "T",
        W => "W",
        Y => "Y",
    }
}

latin_enum! {
    /// Geographic origin of a dictionary entry.
    Geo {
        X => "X",
        A => "A",
        B => "B",
        C => "C",
        D => "D",
        E => "E",
        F => "F",
        G => "G",
        H => "H",
        I => "I",
        J => "J",
        K => "K",
        N => "N",
        P => "P",
        Q => "Q",
        R => "R",
        S => "S",
        U => "U",
    }
}

latin_enum! {
    /// Source reference a dictionary entry was derived from (A..Z).
    Source {
        X => "X",
        A => "A",
        B => "B",
        C => "C",
        D => "D",
        E => "E",
        F => "F",
        G => "G",
        H => "H",
        I => "I",
        J => "J",
        K => "K",
        L => "L",
        M => "M",
        N => "N",
        O => "O",
        P => "P",
        Q => "Q",
        R => "R",
        S => "S",
        T => "T",
        U => "U",
        V => "V",
        W => "W",
        Y => "Y",
        Z => "Z",
    }
}

/// Declension or conjugation: `{which, var}`, each `0..=9` (Ada `Decn_Record`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Decn {
    /// Which declension/conjugation (0 = unknown).
    pub which: u8,
    /// The variant within that declension/conjugation.
    pub var: u8,
}

impl Decn {
    /// Construct a declension/conjugation code.
    ///
    /// ```
    /// use words_core::types::Decn;
    /// let second_declension: Decn = Decn::new(2, 1);
    /// assert_eq!((second_declension.which, second_declension.var), (2, 1));
    /// assert_eq!(Decn::default(), Decn::new(0, 0));
    /// ```
    #[must_use]
    pub const fn new(which: u8, var: u8) -> Self {
        Decn { which, var }
    }
}

/// Tense + voice + mood, the verb's `Tense_Voice_Mood_Record`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TenseVoiceMood {
    /// The tense.
    pub tense: Tense,
    /// The voice.
    pub voice: Voice,
    /// The mood.
    pub mood: Mood,
}

/// Maximum stem length (Ada `Max_Stem_Size`).
pub const MAX_STEM_SIZE: usize = 18;
/// Maximum meaning length (Ada `Max_Meaning_Size`).
pub const MAX_MEANING_SIZE: usize = 80;
/// Maximum ending length (Ada `Max_Ending_Size`).
pub const MAX_ENDING_SIZE: usize = 7;
