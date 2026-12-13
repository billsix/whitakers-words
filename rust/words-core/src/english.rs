//! English-to-Latin lookup (the WORDS `~E` mode).
//!
//! The Ada builds this index offline in three steps, all ported here so the Rust
//! port needs nothing but `DICTLINE.GEN`:
//!
//! 1. `makeewds` ([`extract_records`]) walks every dictionary meaning and pulls
//!    out English words, weeding out stop-words, and writes one
//!    `EWDSLIST.GEN` line per word ([`EwdsRecord::line`]);
//! 2. `sort` orders those lines bytewise (`LC_COLLATE=C`);
//! 3. `makeefil` ([`EnglishIndex::from_records`]) drops duplicate
//!    (word, entry) pairs into the direct-access `EWDSFILE.GEN`.
//!
//! [`EnglishIndex::search`] is `Search_English`: a binary search for the word,
//! then a sort by rank and the dictionary-form listing.
//!
//! The extraction is a literal port, not a cleaned-up one: its output (which
//! words are indexed, with which rank) depends on index arithmetic in the Ada,
//! including the places where an index runs off the end of a string and the
//! Ada `Constraint_Error` handler keeps the words found so far. Indexing goes
//! through [`at`]/[`put`], which take Ada's 1-based indices and return
//! `Err(ConstraintError)` where Ada raises. The `EWDSLIST.GEN` the Ada build
//! writes is the oracle: `tests/english.rs` checks the generated lines against
//! it line for line.

use crate::data::dict::MAX_MEANING_SIZE;
use crate::engine;
use crate::format;
use crate::records::{DictionaryEntry, PartEntry, TranslationRecord};
use crate::types::{Frequency, PartOfSpeech, VerbKind};

/// Ada `Eword_Size`: the width of an English word in the index.
pub const EWORD_SIZE: usize = 24;

/// Ada `Aux_Word_Size` (the unused `Aux` field is always blank).
const AUX_WORD_SIZE: usize = 12;

/// How many words one meaning may yield (Ada `Ewds_Array (1 .. 40)`).
const MAX_WORDS_PER_MEANING: i64 = 40;

/// The size of the Ada `X_Meaning_Type` scratch buffers.
const X_MEANING_SIZE: usize = MAX_MEANING_SIZE * 2 + 20;

/// How many hits `Search_English` can hold (`Output_Array (1 .. 500)`).
const MAX_HITS: usize = 500;

/// How many hits are shown when output trimming is on (`One_Screen`).
const ONE_SCREEN: usize = 6;

/// One English index entry (Ada `Ewds_Record`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EwdsRecord {
    /// The English word, space-padded to [`EWORD_SIZE`] bytes.
    pub word: [u8; EWORD_SIZE],
    /// The 1-based index of the dictionary entry (the Ada line number / MNPC).
    pub n: i64,
    /// The entry's part of speech.
    pub pofs: PartOfSpeech,
    /// The entry's frequency flag.
    pub freq: Frequency,
    /// Which `;`-separated division of the meaning the word came from.
    pub semi: i64,
    /// 15 = a one-word sense in the first division, 10 = a one-word sense
    /// later, 0 = part of a phrase.
    pub kind: i64,
    /// The sort rank (higher is listed first).
    pub rank: i64,
}

impl EwdsRecord {
    /// The all-blank record (Ada `Null_Ewds_Record`).
    fn null() -> Self {
        EwdsRecord {
            word: [b' '; EWORD_SIZE],
            n: 0,
            pofs: PartOfSpeech::X,
            freq: Frequency::X,
            semi: 0,
            kind: 0,
            rank: 0,
        }
    }

    /// The `EWDSLIST.GEN` line for this record (Ada `Ewds_Record_Io.Put`:
    /// the word, a blank `Aux`, then the fields at their `Text_IO` widths).
    ///
    /// ```
    /// use words_core::english::EwdsRecord;
    /// use words_core::types::{Frequency, PartOfSpeech};
    /// let mut word: [u8; 24] = [b' '; 24];
    /// word[..3].copy_from_slice(b"ABC");
    /// let r: EwdsRecord = EwdsRecord { word, n: 60, pofs: PartOfSpeech::N, freq: Frequency::F,
    ///                      semi: 2, kind: 0, rank: 17 };
    /// assert_eq!(r.line(), format!("ABC{}{}60 N      F     2     0    17",
    ///                              " ".repeat(21 + 1 + 12 + 1), " ".repeat(9)));
    /// ```
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "{} {} {:>11} {:<6} {} {:>5} {:>5} {:>5}",
            String::from_utf8_lossy(&self.word),
            " ".repeat(AUX_WORD_SIZE),
            self.n,
            self.pofs.token(),
            self.freq.token(),
            self.semi,
            self.kind,
            self.rank,
        )
    }

    /// The word lower-cased (Ada `Lower_Case (Ewds.W)`), for comparisons.
    fn lower_word(&self) -> [u8; EWORD_SIZE] {
        self.word.map(|c: u8| c.to_ascii_lowercase())
    }
}

/// Where the Ada raises `Constraint_Error` (an index or slice out of range).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ConstraintError;

/// Result of an operation that may raise `Constraint_Error`.
type Ada<T> = Result<T, ConstraintError>;

/// Read `s (i)` of a 1-based Ada string.
fn at(s: &[u8], i: i64) -> Ada<u8> {
    if i >= 1 && (i as usize) <= s.len() {
        Ok(s[(i - 1) as usize])
    } else {
        Err(ConstraintError)
    }
}

/// Write `s (i) := c` in a 1-based Ada string.
fn put(s: &mut [u8], i: i64, c: u8) -> Ada<()> {
    if i >= 1 && (i as usize) <= s.len() {
        s[(i - 1) as usize] = c;
        Ok(())
    } else {
        Err(ConstraintError)
    }
}

/// The slice `s (first .. last)` as a 0-based range: empty when `first > last`
/// (Ada does not check a null slice's bounds), else both bounds must be in
/// range.
fn slice_range(s: &[u8], first: i64, last: i64) -> Ada<std::ops::Range<usize>> {
    if first > last {
        Ok(0..0)
    } else if first >= 1 && (last as usize) <= s.len() {
        Ok((first - 1) as usize..last as usize)
    } else {
        Err(ConstraintError)
    }
}

/// `Ada.Strings.Fixed.Trim (S, Both)`: strip spaces (only spaces) from both
/// ends. GNAT returns the result with bounds starting at 1, as a `Vec` is.
fn ada_trim(s: &[u8]) -> Vec<u8> {
    let start: usize = s.iter().position(|&c: &u8| c != b' ').unwrap_or(s.len());
    let end: usize = s
        .iter()
        .rposition(|&c: &u8| c != b' ')
        .map_or(start, |i: usize| i + 1);
    s[start..end].to_vec()
}

/// Ada `Weed_All`: blank out (`\`) a word fragment that is never worth
/// indexing — one letter, a WORDS abbreviation, an article, a prefix fragment,
/// an ordinal suffix, or anything ending in `.` or `:`.
fn weed_all(w: &mut [u8]) {
    let kill: bool = w.len() <= 1
        || matches!(
            &*w,
            b"DECL"
                | b"DAT"
                | b"ACC"
                | b"ABL"
                | b"ADJ"
                | b"AD"
                | b"BC"
                | b"COMP"
                | b"SUPER"
                | b"DEMONST"
                | b"INDEF"
                | b"INF"
                | b"KLUDGE"
                | b"NE"
                | b"NW"
                | b"SE"
                | b"SW"
                | b"NT"
                | b"OT"
                | b"PASS"
                | b"L+S"
                | b"St"
                | b"a"
                | b"an"
                | b"the"
                | b"The"
                | b"no"
                | b"ad"
                | b"de"
                | b"bi"
                | b"di"
                | b"re"
                | b"ex"
                | b"abb"
                | b"st"
                | b"nd"
                | b"rd"
                | b"th"
        )
        || matches!(w.last(), Some(b'.') | Some(b':'));
    if kill {
        w.fill(b'\\');
    }
}

/// Ada `Weed`: blank out (`\`) a word of a multi-word sense when it is a
/// function word or a generic word for this part of speech (e.g. "man" in an
/// adjective's "wise man"). The lists, including their misspellings and the
/// capitalized `Put`, are the Ada's verbatim.
fn weed(w: &mut [u8], pofs: PartOfSpeech) {
    use PartOfSpeech as P;
    let word: &[u8] = w;
    let kill: bool = (pofs != P::Conj && matches!(word, b"and" | b"or" | b"but" | b"if"))
        || (pofs != P::Prep
            && matches!(
                word,
                b"of"
                    | b"to"
                    | b"in"
                    | b"into"
                    | b"with"
                    | b"w"
                    | b"without"
                    | b"for"
                    | b"per"
                    | b"on"
                    | b"upon"
                    | b"by"
                    | b"from"
                    | b"between"
                    | b"at"
                    | b"towards"
                    | b"under"
                    | b"before"
                    | b"against"
                    | b"around"
                    | b"through"
                    | b"after"
                    | b"like"
                    | b"similar"
                    | b"than"
                    | b"as"
            ))
        || (pofs != P::N
            && matches!(
                word,
                b"person"
                    | b"man"
                    | b"men"
                    | b"woman"
                    | b"member"
                    | b"species"
                    | b"instrument"
                    | b"word"
                    | b"words"
                    | b"parts"
                    | b"title"
                    | b"office"
                    | b"thing"
                    | b"day"
                    | b"land"
                    | b"plant"
                    | b"plants"
                    | b"tree"
                    | b"fish"
                    | b"stone"
                    | b"stones"
                    | b"gem"
                    | b"vessel"
                    | b"pieces"
                    | b"animal"
                    | b"bird"
                    | b"measure"
                    | b"inhabitant"
                    | b"place"
                    | b"tribe"
                    | b"group"
                    | b"official"
                    | b"things"
                    | b"something"
                    | b"law"
            ))
        || matches!(
            word,
            b"something"
                | b"quality"
                | b"heap"
                | b"amount"
                | b"money"
                | b"part"
                | b"front"
                | b"preparation"
                | b"purpose"
                | b"bit"
                | b"way"
                | b"maker"
                | b"material"
                | b"action"
                | b"act"
                | b"form"
                | b"point"
                | b"right"
                | b"order"
                | b"area"
                | b"rest"
                | b"cover"
                | b"Rome"
                | b"rome"
                | b"praenomen"
                | b"gens"
                | b"offering"
                | b"note"
                | b"water"
                | b"ear"
                | b"end"
                | b"ritual"
                | b"rite"
                | b"hair"
                | b"time"
                | b"charactistic"
                | b"building"
                | b"sea"
                | b"ship"
        )
        || (pofs != P::Adj
            && matches!(
                word,
                b"some"
                    | b"several"
                    | b"another"
                    | b"male"
                    | b"legal"
                    | b"female"
                    | b"official"
                    | b"no"
                    | b"wild"
                    | b"dark"
                    | b"sacred"
                    | b"Roman"
                    | b"roman"
                    | b"precious"
                    | b"short"
                    | b"long"
                    | b"low"
                    | b"young"
                    | b"old"
                    | b"large"
                    | b"light"
                    | b"round"
                    | b"high"
                    | b"near"
                    | b"little"
                    | b"small"
                    | b"more"
                    | b"military"
                    | b"many"
                    | b"suitable"
                    | b"hot"
                    | b"used"
                    | b"joint"
                    | b"proper"
                    | b"great"
                    | b"full"
                    | b"sexual"
                    | b"public"
                    | b"white"
                    | b"secret"
                    | b"hard"
                    | b"good"
                    | b"fine"
                    | b"common"
            ))
        || (pofs != P::Adv
            && matches!(
                word,
                b"up"
                    | b"out"
                    | b"over"
                    | b"down"
                    | b"back"
                    | b"forth"
                    | b"foward"
                    | b"about"
                    | b"together"
                    | b"off"
                    | b"much"
                    | b"throughly"
                    | b"closly"
                    | b"well"
                    | b"very"
                    | b"not"
                    | b"too"
                    | b"also"
                    | b"when"
                    | b"where"
                    | b"then"
                    | b"there"
                    | b"so"
            ))
        || (pofs != P::Pron
            && pofs != P::Pack
            && matches!(
                word,
                b"one"
                    | b"ones"
                    | b"he"
                    | b"any"
                    | b"anyone"
                    | b"anything"
                    | b"each"
                    | b"every"
                    | b"other"
                    | b"you"
                    | b"who"
                    | b"whatever"
                    | b"oneself"
                    | b"self"
                    | b"all"
                    | b"it"
                    | b"this"
                    | b"she"
                    | b"such"
                    | b"what"
                    | b"which"
                    | b"that"
                    | b"same"
            ))
        || matches!(
            word,
            b"kind"
                | b"manner"
                | b"variety"
                | b"its"
                | b"own"
                | b"his"
                | b"ones"
                | b"one's"
                | b"pertaining"
                | b"belonging"
                | b"containing"
                | b"consisting"
                | b"relating"
                | b"resembling"
                | b"abounding"
                | b"concerned"
                | b"producing"
                | b"connected"
                | b"made"
                | b"used"
                | b"having"
        )
        || (pofs != P::V
            && matches!(
                word,
                b"take"
                    | b"make"
                    | b"go"
                    | b"bring"
                    | b"cut"
                    | b"Put"
                    | b"set"
                    | b"grow"
                    | b"give"
                    | b"cause"
                    | b"turn"
                    | b"fall"
                    | b"hold"
                    | b"keep"
                    | b"construct"
                    | b"throw"
                    | b"lay"
                    | b"remove"
                    | b"produce"
                    | b"use"
                    | b"order"
                    | b"provide"
                    | b"being"
                    | b"making"
                    | b"lacking"
            ))
        || matches!(
            word,
            b"have"
                | b"has"
                | b"had"
                | b"was"
                | b"be"
                | b"become"
                | b"can"
                | b"do"
                | b"may"
                | b"must"
                | b"let"
                | b"is"
                | b"been"
                | b"begin"
        );
    if kill {
        w.fill(b'\\');
    }
}

/// One slot of the Ada `Ewa` work array: the word being built and its
/// division / kind. (The other `Ewds_Record` fields stay null in `Ewa`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    word: [u8; EWORD_SIZE],
    semi: i64,
    kind: i64,
}

/// The empty slot (`Null_Ewds_Record`, as far as `Ewa` uses it).
const NULL_SLOT: Slot = Slot {
    word: [b' '; EWORD_SIZE],
    semi: 0,
    kind: 0,
};

/// The Ada `Ewa : Ewds_Array (1 .. 40)`, with 1-based checked access.
struct Slots([Slot; MAX_WORDS_PER_MEANING as usize]);

impl Slots {
    fn get(&mut self, n: i64) -> Ada<&mut Slot> {
        if (1..=MAX_WORDS_PER_MEANING).contains(&n) {
            Ok(&mut self.0[(n - 1) as usize])
        } else {
            Err(ConstraintError)
        }
    }
}

/// Ada `Extract_Words`: split a meaning into English words. Returns the slots
/// and `N`, the count of slots to read (some may hold blank words). On a
/// `Constraint_Error` the Ada handler returns normally, so the slots filled so
/// far are kept with `N` as it stood, and the de-duplication and dangler
/// clean-up at the end are skipped; this does the same.
fn extract_words(s: &[u8], pofs: PartOfSpeech) -> (Slots, i64) {
    /// The body, up to where the Ada would raise.
    fn extract_words_body(s: &[u8], pofs: PartOfSpeech, ewa: &mut Slots, n: &mut i64) -> Ada<()> {
        /// The word kind: a one-word sense ranks above a word in a phrase.
        fn kind_of(pure: bool, k: i64) -> i64 {
            match (pure, k) {
                (true, 1) => 15,
                (true, _) => 10,
                (false, _) => 0,
            }
        }

        let s_last: i64 = s.len() as i64;
        let mut j: i64; // position in the word being built
        let mut k: i64 = 0; // `;` divisions seen
        let mut l: i64 = 1; // position in the meaning
        let mut im: i64; // position in the current division
        let mut ic: i64; // position in the current comma clause; shared below
        *n = 1;
        *ewa.get(*n)? = NULL_SLOT;

        if at(s, 1)? == b'|' {
            k = 3;
        }

        while l <= s_last {
            if at(s, l)? == b' ' {
                l += 1;
            }
            let mut semi: Vec<u8> = vec![b' '; X_MEANING_SIZE];
            im = 1;

            // Extract_Semi: copy one `;` division, dropping `|`, digits and `( .. )`.
            loop {
                let c: u8 = at(s, l)?;
                if c == b'|' || c.is_ascii_digit() {
                    // ignored
                } else if c == b';' {
                    k += 1;
                    l += 1;
                    break;
                } else if c == b'(' {
                    while at(s, l)? != b')' {
                        if l == s_last {
                            break;
                        }
                        l += 1;
                    }
                    if l > s_last {
                        l = s_last;
                    } else if at(s, l)? == b';' {
                        break;
                    }
                    if l >= s_last {
                        break;
                    }
                } else if l == s_last {
                    l += 1;
                    break;
                } else {
                    put(&mut semi, im, c)?;
                    im += 1;
                }
                l += 1;
            }

            // Process_Semi: split the division into comma clauses.
            let sm: Vec<u8> = ada_trim(&semi);
            let sm_last: i64 = sm.len() as i64;
            if sm_last > 0 {
                im = 1;
                ic = 1;
                while im <= sm_last {
                    let mut comma: Vec<u8> = vec![b' '; X_MEANING_SIZE];

                    // Find_Comma
                    loop {
                        if at(&sm, im)? == b'(' {
                            while at(&sm, im)? != b')' {
                                im += 1;
                            }
                            im += 1;
                            // The Ada then tests `Im >= End_Semi` with End_Semi = 1,
                            // which always holds.
                            break;
                        }
                        if at(&sm, im)? == b'[' {
                            // Take the end of a `[ .. => .. ]` gloss.
                            while at(&sm, im)? != b'>' {
                                if at(&sm, im)? == b']' {
                                    break;
                                }
                                im += 1;
                            }
                            im += 1;
                            if at(&sm, im)? == b';' {
                                ic = 1;
                                im += 1;
                                break;
                            } else if at(&sm, im)? == b' ' {
                                im += 1;
                            }
                        }
                        if im > sm_last {
                            break;
                        }
                        let c: u8 = at(&sm, im)?;
                        if c == b',' {
                            ic = 1;
                            im += 1;
                            break;
                        } else if im >= sm_last || im == s_last {
                            // (`S'Last` here is the whole meaning's, as in the Ada.)
                            put(&mut comma, ic, c)?;
                            ic = 1;
                            break;
                        } else {
                            put(&mut comma, ic, c)?;
                            im += 1;
                            ic += 1;
                        }
                    }
                    im += 1;

                    // Process_Comma: weed the clause, then cut it into words.
                    let mut cs: Vec<u8> = ada_trim(&comma);
                    let cs_last: i64 = cs.len() as i64;
                    if cs_last > 0 {
                        let pure: bool = !cs.contains(&b' ');
                        let mut w_start: i64 = 1;
                        let mut w_end: i64 = cs_last;
                        for iw in 1..=cs_last {
                            let c: u8 = at(&cs, iw)?;
                            if c == b'(' || c == b'[' {
                                w_start = iw + 1;
                            } else if matches!(
                                c,
                                b' ' | b'_'
                                    | b'-'
                                    | b'\''
                                    | b'!'
                                    | b'/'
                                    | b':'
                                    | b'.'
                                    | b')'
                                    | b']'
                            ) || iw == cs_last
                            {
                                if iw == cs_last {
                                    w_end = iw;
                                } else if iw != 1 {
                                    w_end = iw - 1;
                                }
                                if at(&cs, w_start)? == b'"' {
                                    w_start += 1;
                                } else if at(&cs, w_end)? == b'"' {
                                    w_end -= 1;
                                }
                                let range: std::ops::Range<usize> =
                                    slice_range(&cs, w_start, w_end)?;
                                weed_all(&mut cs[range.clone()]);
                                if !pure {
                                    weed(&mut cs[range], pofs);
                                }
                                w_start = iw + 1;
                            }
                        }

                        ic = 1;
                        j = 1;
                        while ic <= cs_last {
                            let c: u8 = at(&cs, ic)?;
                            if matches!(c, b'"' | b'(' | b'?' | b'~' | b'*' | b'%' | b'.' | b'\\')
                                || c.is_ascii_digit()
                            {
                                ic += 1;
                            } else if matches!(
                                c,
                                b'/' | b' '
                                    | b'\''
                                    | b'-'
                                    | b'+'
                                    | b'_'
                                    | b'='
                                    | b'>'
                                    | b')'
                                    | b']'
                                    | b'!'
                                    | b':'
                            ) {
                                let slot: &mut Slot = ewa.get(*n)?;
                                slot.semi = k;
                                slot.kind = kind_of(pure, k);
                                *n += 1;
                                ic += 1;
                                j = 1;
                                *ewa.get(*n)? = NULL_SLOT;
                            } else if ic == cs_last {
                                let slot: &mut Slot = ewa.get(*n)?;
                                put(&mut slot.word, j, c)?;
                                slot.semi = k;
                                slot.kind = kind_of(pure, k);
                                *n += 1;
                                *ewa.get(*n)? = NULL_SLOT;
                                break;
                            } else {
                                put(&mut ewa.get(*n)?.word, j, c)?;
                                j += 1;
                                ic += 1;
                            }
                        }
                    }
                }
            }

            if l < s_last && at(s, l)? == b';' {
                l += 1;
            }
            // Skip blanks. The Ada `for J in L .. S'Last` fixes its range on entry,
            // so `jj` steps independently of the `l` it advances.
            let mut jj: i64 = l;
            while jj < s_last && at(s, jj)? == b' ' {
                l += 1;
                jj += 1;
            }
            if l >= s_last {
                break;
            }
        }

        // Drop_Dupes: blank every later repeat of a word.
        for z in 0..ewa.0.len() {
            if ewa.0[z].word != NULL_SLOT.word {
                for zz in z + 1..ewa.0.len() {
                    if ewa.0[zz].word == ewa.0[z].word {
                        ewa.0[zz].word = NULL_SLOT.word;
                    }
                }
            }
        }
        // Clean up danglers (twice, as the Ada does).
        for _ in 0..2 {
            if *ewa.get(*n)? == NULL_SLOT {
                *n -= 1;
            }
        }
        Ok(())
    }

    let mut ewa: Slots = Slots([NULL_SLOT; MAX_WORDS_PER_MEANING as usize]);
    let mut n: i64 = 1;
    // An error here was handled by the Ada handler; `n` and `ewa` are kept.
    let _handled: Ada<()> = extract_words_body(s, pofs, &mut ewa, &mut n);
    (ewa, n)
}

/// Ada `makeewds`: the English index records for the whole dictionary, in
/// dictionary order. `means` are the Ada-view meanings
/// ([`crate::data::dict::parse_with_ada_meanings`]), parallel to `entries`.
///
/// ```
/// use words_core::english::{extract_records, EwdsRecord};
/// # use words_core::data::dict;
/// # use words_core::records::DictionaryEntry;
/// # let (entries, means): (Vec<DictionaryEntry>, Vec<String>) = dict::parse_with_ada_meanings(
/// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\r\n\
/// #      virgo              virgin                                                   N      3 1 F P          X X X A O maiden, young woman;\r\n",
/// # )
/// # .expect("valid");
/// let records: Vec<EwdsRecord> = extract_records(&entries, &means);
/// let words: Vec<(String, i64)> = records
///     .iter()
///     .map(|r: &EwdsRecord| (String::from_utf8_lossy(&r.word).trim_end().to_string(), r.n))
///     .collect();
/// // `Weed` drops `young`, one of the words the Ada never indexes.
/// assert_eq!(
///     words,
///     [("girl", 1), ("maiden", 1), ("maiden", 2), ("woman", 2)]
///         .map(|(word, n): (&str, i64)| (word.to_string(), n))
/// );
/// ```
///
/// # Panics
/// If a meaning yields more than the 40 words the Ada `Ewa` array holds (the
/// Ada `makeewds` stops there with `Constraint_Error`); no shipped meaning does.
#[must_use]
pub fn extract_records(entries: &[DictionaryEntry], means: &[String]) -> Vec<EwdsRecord> {
    let mut out: Vec<EwdsRecord> = Vec::new();
    for (idx, (de, mean)) in entries.iter().zip(means).enumerate() {
        if let PartEntry::Verb(v) = &de.part {
            if v.con.which == 8 {
                continue;
            }
        }
        // `Add_Hyphenated` is applied to the meaning first in the Ada, but its
        // `Hyphenated` flag is never set and every branch copies its input, so
        // it returns its argument unchanged.
        let (ewa, n): (Slots, i64) = extract_words(&ada_trim(mean.as_bytes()), de.part.pos());
        for i in 1..=n {
            let slot: Slot = *ewa
                .0
                .get((i - 1) as usize)
                .expect("Ada makeewds would stop here: Ewa index past 40");
            let word: Vec<u8> = ada_trim(&slot.word);
            if word.is_empty() {
                continue;
            }
            let mut padded: [u8; EWORD_SIZE] = [b' '; EWORD_SIZE];
            let len: usize = word.len().min(EWORD_SIZE);
            padded[..len].copy_from_slice(&word[..len]);
            let freq: Frequency = de.tran.freq;
            let mut rank: i64 =
                80 - i64::from(freq.ord()) * 10 + slot.kind + (slot.semi - 1) * (-3);
            if freq == Frequency::N {
                rank += 25;
            }
            out.push(EwdsRecord {
                word: padded,
                n: (idx + 1) as i64,
                pofs: de.part.pos(),
                freq,
                semi: slot.semi,
                kind: slot.kind,
                rank,
            });
        }
    }
    out
}

/// The English index as the Ada `EWDSFILE.GEN` holds it.
#[derive(Debug, Clone)]
pub struct EnglishIndex {
    /// The records in file order; `file[0]` is record 1.
    file: Vec<EwdsRecord>,
}

impl From<Vec<EwdsRecord>> for EnglishIndex {
    /// [`EnglishIndex::from_records`].
    fn from(records: Vec<EwdsRecord>) -> Self {
        EnglishIndex::from_records(records)
    }
}

impl EnglishIndex {
    /// Build the index from `makeewds` records: sort their lines bytewise
    /// (`LC_COLLATE=C sort`), then apply `makeefil`. `makeefil` keeps one record
    /// per (word, entry) run (the larger `kind`, then the smaller `semi`), starts
    /// the file with the null record it begins with, and never writes the last
    /// run; all three are kept because the binary search sees them.
    ///
    /// ```
    /// use words_core::english::{self, EnglishIndex};
    /// # use words_core::data::dict;
    /// # use words_core::records::DictionaryEntry;
    /// # let (entries, means): (Vec<DictionaryEntry>, Vec<String>) = dict::parse_with_ada_meanings(
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\r\n\
    /// #      virgo              virgin                                                   N      3 1 F P          X X X A O maiden, young woman;\r\n",
    /// # )
    /// # .expect("valid");
    /// let index: EnglishIndex = EnglishIndex::from_records(english::extract_records(&entries, &means));
    /// // The null record, then one record per (word, entry) run except the last
    /// // (`woman` in entry 2).
    /// assert_eq!(index.len(), 4);
    /// let same: EnglishIndex = english::extract_records(&entries, &means).into();
    /// assert_eq!(same.len(), index.len());
    /// ```
    #[must_use]
    pub fn from_records(records: Vec<EwdsRecord>) -> Self {
        let mut keyed: Vec<(String, EwdsRecord)> = records
            .into_iter()
            .map(|r: EwdsRecord| (r.line(), r))
            .collect();
        keyed.sort_by(|a: &(String, EwdsRecord), b: &(String, EwdsRecord)| {
            a.0.as_bytes().cmp(b.0.as_bytes())
        });

        let mut file: Vec<EwdsRecord> = Vec::new();
        let mut current: EwdsRecord = EwdsRecord::null();
        for (_, new) in keyed {
            if current.word == new.word && current.n == new.n {
                if current.kind < new.kind || (current.kind == new.kind && current.semi > new.semi)
                {
                    current = new;
                }
            } else {
                file.push(std::mem::replace(&mut current, new));
            }
        }
        EnglishIndex { file }
    }

    /// Build the index straight from the dictionary (the Ada `makeewds`, then
    /// `makeefil`).
    ///
    /// ```
    /// use words_core::english::EnglishIndex;
    /// # use words_core::data::dict;
    /// # use words_core::records::DictionaryEntry;
    /// # let (entries, means): (Vec<DictionaryEntry>, Vec<String>) = dict::parse_with_ada_meanings(
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\r\n\
    /// #      virgo              virgin                                                   N      3 1 F P          X X X A O maiden, young woman;\r\n",
    /// # )
    /// # .expect("valid");
    /// assert_eq!(EnglishIndex::build(&entries, &means).len(), 4);
    /// ```
    #[must_use]
    pub fn build(entries: &[DictionaryEntry], means: &[String]) -> Self {
        Self::from_records(extract_records(entries, means))
    }

    /// The number of records, the Ada `Size (Ewds_File)` (example on
    /// [`EnglishIndex::from_records`]).
    #[must_use]
    pub fn len(&self) -> usize {
        self.file.len()
    }

    /// Whether the index holds no records, as one built from no records does
    /// (otherwise it holds at least the null record):
    ///
    /// ```
    /// use words_core::english::EnglishIndex;
    /// assert!(EnglishIndex::from_records(Vec::new()).is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.file.is_empty()
    }

    /// Record `j` (1-based, as `Set_Index`/`Read` count).
    fn rec(&self, j: i64) -> &EwdsRecord {
        &self.file[(j - 1) as usize]
    }

    /// The hits for an English word, in `Search_English` order: the binary
    /// search, the part-of-speech filter and the rank sort. `Err` holds the hit
    /// count when there are more than the Ada's 500-slot buffer holds.
    ///
    /// # Errors
    /// `Err(500)` when the word has more hits than that buffer holds; the Ada
    /// prints its `NUMBER_OF_HITS` exception line instead of the hits.
    ///
    /// ```
    /// use words_core::english::{EnglishIndex, EwdsRecord};
    /// use words_core::types::PartOfSpeech;
    /// # use words_core::data::dict;
    /// # use words_core::records::DictionaryEntry;
    /// # let (entries, means): (Vec<DictionaryEntry>, Vec<String>) = dict::parse_with_ada_meanings(
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\r\n\
    /// #      virgo              virgin                                                   N      3 1 F P          X X X A O maiden, young woman;\r\n",
    /// # )
    /// # .expect("valid");
    /// let index: EnglishIndex = EnglishIndex::build(&entries, &means);
    /// let hits: Vec<&EwdsRecord> = index.hits("Maiden", PartOfSpeech::X).expect("few hits");
    /// // Both entries; `maiden` is the first word of `virgo`'s meaning, so it ranks first.
    /// assert_eq!(hits.iter().map(|r: &&EwdsRecord| r.n).collect::<Vec<i64>>(), [2, 1]);
    /// assert!(index.hits("maiden", PartOfSpeech::V).expect("few hits").is_empty());
    /// ```
    pub fn hits(&self, input_word: &str, pofs: PartOfSpeech) -> Result<Vec<&EwdsRecord>, usize> {
        let mut input: [u8; EWORD_SIZE] = [b' '; EWORD_SIZE];
        for (dst, src) in input.iter_mut().zip(input_word.bytes()) {
            *dst = src.to_ascii_lowercase();
        }
        let mut hits: Vec<&EwdsRecord> = Vec::new();
        if self.file.is_empty() {
            return Ok(hits);
        }

        let mut j1: i64 = 1;
        let mut j2: i64 = self.file.len() as i64;
        let mut first_try: bool = true;
        let mut second_try: bool = true;
        let mut j: i64 = (j1 + j2) / 2;
        'search: loop {
            if j1 == j2 - 1 || j1 == j2 {
                if first_try {
                    j = j1;
                    first_try = false;
                } else if second_try {
                    j = j2;
                    second_try = false;
                } else {
                    break 'search;
                }
            }
            match self.rec(j).lower_word().cmp(&input) {
                std::cmp::Ordering::Less => {
                    j1 = j;
                    j = (j1 + j2) / 2;
                }
                std::cmp::Ordering::Greater => {
                    j2 = j;
                    j = (j1 + j2) / 2;
                }
                std::cmp::Ordering::Equal => {
                    for i in (j1..=j).rev() {
                        let r: &EwdsRecord = self.rec(i);
                        if r.lower_word() != input {
                            break;
                        }
                        if engine::pos_le(r.pofs, pofs) {
                            hits.push(r);
                        }
                    }
                    for i in j + 1..=j2 {
                        let r: &EwdsRecord = self.rec(i);
                        if r.lower_word() != input {
                            break 'search;
                        }
                        if engine::pos_le(r.pofs, pofs) {
                            hits.push(r);
                        }
                    }
                    break 'search;
                }
            }
        }
        if hits.len() > MAX_HITS {
            return Err(MAX_HITS);
        }
        // The Ada bubble sort is stable, as `sort_by` is.
        hits.sort_by(|a: &&EwdsRecord, b: &&EwdsRecord| {
            b.rank
                .cmp(&a.rank)
                .then(a.freq.ord().cmp(&b.freq.ord()))
                .then(a.semi.cmp(&b.semi))
        });
        Ok(hits)
    }

    /// The text `Search_English` prints for a word (with output trimming on,
    /// as the shipped `WORD.MDV` sets it). Meaning lines carry no CR.
    ///
    /// ```
    /// use words_core::english::EnglishIndex;
    /// use words_core::types::PartOfSpeech;
    /// # use words_core::data::dict;
    /// # use words_core::records::DictionaryEntry;
    /// # let (entries, means): (Vec<DictionaryEntry>, Vec<String>) = dict::parse_with_ada_meanings(
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\r\n\
    /// #      virgo              virgin                                                   N      3 1 F P          X X X A O maiden, young woman;\r\n",
    /// # )
    /// # .expect("valid");
    /// let index: EnglishIndex = EnglishIndex::build(&entries, &means);
    /// let text: String = index.search(&entries, &means, "girl", PartOfSpeech::N);
    /// assert_eq!(
    ///     text.lines().map(str::trim_end).collect::<Vec<&str>>(),
    ///     ["", "puella, puellae  N (1st) F     1 1  F   [XXXBO]", "girl; maiden;"]
    /// );
    /// assert_eq!(index.search(&entries, &means, "boy", PartOfSpeech::X), "No Match\n");
    /// ```
    #[must_use]
    pub fn search(
        &self,
        entries: &[DictionaryEntry],
        means: &[String],
        input_word: &str,
        pofs: PartOfSpeech,
    ) -> String {
        let hits: Vec<&EwdsRecord> = match self.hits(input_word, pofs) {
            Ok(hits) => hits,
            Err(count) => return format!("exception SEARCH NUMBER_OF_HITS = {count:>4}\n"),
        };
        if hits.is_empty() {
            return "No Match\n".to_string();
        }
        let mut out: String = String::new();
        for hit in hits.iter().take(ONE_SCREEN) {
            let idx: usize = (hit.n - 1) as usize;
            let de: &DictionaryEntry = &entries[idx];
            out.push('\n');
            out.push_str(&format::dictionary_form(de));
            out.push_str("   ");
            match &de.part {
                PartEntry::Noun(noun) => {
                    out.push_str(&format!(
                        "  {} {}  {}  ",
                        noun.decl.which,
                        noun.decl.var,
                        noun.gender.token()
                    ));
                }
                PartEntry::Verb(verb) => {
                    out.push_str(&format!("  {} {}", verb.con.which, verb.con.var));
                    if !matches!(verb.kind, VerbKind::X | VerbKind::ToBe | VerbKind::ToBeing) {
                        out.push_str(&format!("  {}  ", verb.kind.token()));
                    }
                }
                _ => {}
            }
            let t: &TranslationRecord = &de.tran;
            out.push_str(&format!(
                " [{}{}{}{}{}]  \n",
                t.age.token(),
                t.area.token(),
                t.geo.token(),
                t.freq.token(),
                t.source.token()
            ));
            let mean_text: String =
                String::from_utf8_lossy(&ada_trim(means[idx].as_bytes())).into_owned();
            out.push_str(mean_text.strip_suffix('\r').unwrap_or(&mean_text));
            out.push('\n');
        }
        if hits.len() > ONE_SCREEN {
            out.push_str("*\n");
        }
        out
    }
}
