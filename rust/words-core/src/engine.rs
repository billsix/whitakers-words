//! The analysis engine: load the data into in-memory indexes, then for an input
//! word try every stem/ending split, match endings against the inflection table
//! and stems against the dictionary, and assemble the surviving analyses.
//!
//! This ports the common path of the Ada `word_package.adb` (`Run_Inflections`,
//! `Search_Dictionaries`, `Reduce_Stem_List`, `Order_Stems`, `Array_Stems`) and
//! the enclitic handling and suffix application of `parse.adb`, parsing the
//! shipped text data directly instead of the binary stem/index files. Prefixes,
//! syncope and `tricks` are not yet ported.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::data::addons::{AddonEntry, AddonKind};
use crate::data::{addons, dict, inflects, uniques, DataError};
use crate::english::EnglishIndex;
use crate::records::{
    AdjMorph, AdjectiveEntry, DictionaryEntry, InflectionRecord, NounEntry, NounMorph, NumMorph,
    NumeralEntry, ParseRecord, PartEntry, PronounEntry, Quality, VerbEntry, VerbMorph, VparMorph,
};
use crate::types::{
    Age, Comparison, Decn, DictionaryKind, Frequency, Gender, NounKind, NumeralSort, PartOfSpeech,
    PronounKind, VerbKind, MAX_ENDING_SIZE, MAX_STEM_SIZE,
};

/// The data directory: `WHITAKERS_WORDS_DATADIR` if set, else the first of the
/// current directory and its ancestors that holds `INFLECTS.LAT`, else `.`.
///
/// ```
/// let dir: std::path::PathBuf = words_core::engine::find_datadir();
/// assert!(dir.join("INFLECTS.LAT").is_file());
/// ```
#[must_use]
pub fn find_datadir() -> PathBuf {
    if let Ok(dir) = std::env::var("WHITAKERS_WORDS_DATADIR") {
        return PathBuf::from(dir);
    }
    let mut dir: PathBuf = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("INFLECTS.LAT").is_file() {
            return dir;
        }
        if !dir.pop() {
            return PathBuf::from(".");
        }
    }
}

/// Fold a string to the canonical form used for matching: lower-case, with
/// `v`→`u` and `j`→`i` (mirrors the Ada `Equ`/`First_Two` letter folding).
///
/// ```
/// use words_core::engine::fold;
/// assert_eq!(fold("VIR"), "uir");
/// assert_eq!(fold("jam"), "iam");
/// ```
#[must_use]
pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c: char| match c.to_ascii_lowercase() {
            'v' => 'u',
            'j' => 'i',
            other => other,
        })
        .collect()
}

/// `Eff_Part`: participle and supine inflections attach to verb entries.
fn eff_part(pos: PartOfSpeech) -> PartOfSpeech {
    match pos {
        PartOfSpeech::Vpar | PartOfSpeech::Supine => PartOfSpeech::V,
        other => other,
    }
}

/// Ada `Adj_Comp_From_Key`.
fn adj_comp_from_key(key: u8) -> Comparison {
    match key {
        0..=2 => Comparison::Pos,
        3 => Comparison::Comp,
        4 => Comparison::Super,
        _ => Comparison::X,
    }
}

/// Ada `Adv_Comp_From_Key`.
fn adv_comp_from_key(key: u8) -> Comparison {
    match key {
        1 => Comparison::Pos,
        2 => Comparison::Comp,
        3 => Comparison::Super,
        _ => Comparison::X,
    }
}

/// Ada `Num_Sort_From_Key`.
fn num_sort_from_key(key: u8) -> NumeralSort {
    match key {
        1 => NumeralSort::Card,
        2 => NumeralSort::Ord,
        3 => NumeralSort::Dist,
        4 => NumeralSort::Adverb,
        _ => NumeralSort::X,
    }
}

/// Declension containment, Ada `"<=" (Left, Right : Decn_Record)`:
/// true if `right == left`, or `right == (0,0)` with `left.which /= 9`, or
/// `right == (left.which, 0)`.
fn decn_le(left: Decn, right: Decn) -> bool {
    right == left
        || (right == Decn::new(0, 0) && left.which != 9)
        || right == Decn::new(left.which, 0)
}

/// Comparison containment, Ada `"<=" (Comparison_Type)`: `right == left` or
/// `right == X`.
fn comparison_le(left: Comparison, right: Comparison) -> bool {
    right == left || right == Comparison::X
}

/// Part-of-speech containment, Ada `"<=" (Part_Of_Speech_Type)`:
/// `right == left`, or `left == Pack && right == Pron`, or `right == X`.
pub(crate) fn pos_le(left: PartOfSpeech, right: PartOfSpeech) -> bool {
    right == left
        || (left == PartOfSpeech::Pack && right == PartOfSpeech::Pron)
        || right == PartOfSpeech::X
}

/// The stem-key test of `Reduce_Stem_List`: a dictionary stem with key `stem_key`
/// (of an entry of part `pos`) takes an inflection or suffix wanting `wanted`
/// when the keys agree under the local `"<="` (`wanted == stem_key` or
/// `wanted == 0`), or when a key-0 noun, adjective or verb stem meets key 1 or 2.
fn key_matches(stem_key: u8, wanted: u8, pos: PartOfSpeech) -> bool {
    wanted == stem_key
        || wanted == 0
        || (stem_key == 0
            && matches!(pos, PartOfSpeech::N | PartOfSpeech::Adj | PartOfSpeech::V)
            && (wanted == 1 || wanted == 2))
}

/// A parse of a general-dictionary entry: `stem` plus inflection `inf`,
/// re-qualified as `qual`, for entry `mnpc`.
fn general_parse(stem: &str, inf: &InflectionRecord, qual: Quality, mnpc: usize) -> ParseRecord {
    ParseRecord {
        stem: stem.to_string(),
        ir: InflectionRecord {
            qual,
            key: inf.key,
            ending: inf.ending.clone(),
            age: inf.age,
            freq: inf.freq,
        },
        dict_kind: DictionaryKind::General,
        mnpc,
    }
}

/// The line an addon (a tackon or suffix) contributes to a word's analyses.
fn addon_parse(text: &str, qual: Quality, addon_idx: usize) -> ParseRecord {
    ParseRecord {
        stem: text.to_string(),
        ir: InflectionRecord {
            qual,
            key: 0,
            ending: String::new(),
            age: Age::X,
            freq: Frequency::X,
        },
        dict_kind: DictionaryKind::Addons,
        mnpc: addon_idx,
    }
}

/// A parsed suffix addon: the text to strip, its connect character, the root
/// part of speech/key it applies to, and the target part/key it produces.
struct SuffixData {
    /// Index into [`Db::addons`] (for the meaning).
    addon_idx: usize,
    /// The suffix text (what is appended to the root stem).
    fix: String,
    /// The connect character required before the suffix, if any.
    connect: Option<char>,
    /// The part of speech the suffix attaches to.
    root: PartOfSpeech,
    /// The stem key on the root the suffix attaches to.
    root_key: u8,
    /// The part the suffix produces.
    target: PartEntry,
    /// The stem key of the produced part.
    target_key: u8,
}

impl SuffixData {
    /// Parse a suffix addon's entry-fields line: `Root RootKey TargetPOS
    /// <fields…> TargetKey`. `None` when the line does not have that shape.
    fn parse(addon_idx: usize, addon: &AddonEntry) -> Option<Self> {
        /// Parse token `i` as `T`, or `None` if absent/invalid.
        fn tok_at<T: std::str::FromStr>(tokens: &[&str], i: usize) -> Option<T> {
            tokens.get(i)?.parse().ok()
        }

        /// A `Decn` from tokens `i` and `i+1`.
        fn decn_at(tokens: &[&str], i: usize) -> Option<Decn> {
            Some(Decn::new(tok_at(tokens, i)?, tok_at(tokens, i + 1)?))
        }

        /// The [`PartEntry`] a `POS <fields…>` token list describes.
        fn part_from_tokens(tokens: &[&str]) -> Option<PartEntry> {
            Some(match tokens.first()?.parse::<PartOfSpeech>().ok()? {
                PartOfSpeech::N => PartEntry::Noun(NounEntry {
                    decl: decn_at(tokens, 1)?,
                    gender: tok_at::<Gender>(tokens, 3)?,
                    kind: tok_at::<NounKind>(tokens, 4).unwrap_or_default(),
                }),
                PartOfSpeech::Pron => PartEntry::Pron(PronounEntry {
                    decl: decn_at(tokens, 1)?,
                    kind: tok_at::<PronounKind>(tokens, 3).unwrap_or_default(),
                }),
                PartOfSpeech::Pack => PartEntry::Pack(PronounEntry {
                    decl: decn_at(tokens, 1)?,
                    kind: tok_at::<PronounKind>(tokens, 3).unwrap_or_default(),
                }),
                PartOfSpeech::Adj => PartEntry::Adj(AdjectiveEntry {
                    decl: decn_at(tokens, 1)?,
                    co: tok_at::<Comparison>(tokens, 3).unwrap_or_default(),
                }),
                PartOfSpeech::Num => PartEntry::Num(NumeralEntry {
                    decl: decn_at(tokens, 1)?,
                    sort: tok_at::<NumeralSort>(tokens, 3).unwrap_or_default(),
                    value: tok_at::<u8>(tokens, 4).map_or(0, u16::from),
                }),
                PartOfSpeech::Adv => {
                    PartEntry::Adv(tok_at::<Comparison>(tokens, 1).unwrap_or_default())
                }
                PartOfSpeech::V => PartEntry::Verb(VerbEntry {
                    con: decn_at(tokens, 1)?,
                    kind: tok_at::<VerbKind>(tokens, 3).unwrap_or_default(),
                }),
                _ => return None,
            })
        }

        let tokens: Vec<&str> = addon.entry_line.split_whitespace().collect();
        if tokens.len() < 4 {
            return None;
        }
        Some(SuffixData {
            addon_idx,
            fix: addon.text.clone(),
            connect: addon.connect.chars().next(),
            root: tokens[0].parse().ok()?,
            root_key: tokens[1].parse().ok()?,
            target: part_from_tokens(&tokens[2..tokens.len() - 1])?,
            target_key: tokens[tokens.len() - 1].parse().ok()?,
        })
    }

    /// Strip this suffix from a candidate stem, returning the base stem (which
    /// keeps the connect character) if it was present — Ada `Subtract_Suffix`.
    fn subtract(&self, stem: &str) -> Option<String> {
        let z: usize = self.fix.len();
        if stem.len() <= z || fold(&stem[stem.len() - z..]) != fold(&self.fix) {
            return None;
        }
        if let Some(connect) = self.connect {
            if stem[..stem.len() - z].chars().next_back()? != connect {
                return None;
            }
        }
        Some(stem[..stem.len() - z].to_string())
    }
}

/// The loaded data and the indexes built over it.
pub struct Db {
    /// All inflection records (file order).
    pub inflections: Vec<InflectionRecord>,
    /// Folded non-empty ending → indices into `inflections`.
    ending_index: HashMap<String, Vec<usize>>,
    /// Indices of the size-0 (blank) inflections.
    blank_inflections: Vec<usize>,
    /// All dictionary entries (file order; the MNPC is an index into this).
    pub entries: Vec<DictionaryEntry>,
    /// Folded stem text → (entry index, stem key 1..=4).
    stem_index: HashMap<String, Vec<(usize, u8)>>,
    /// All addon records.
    pub addons: Vec<AddonEntry>,
    /// Indices into `addons` of the enclitic tackons, in priority order
    /// (`que`, `ne`, `ve`, `est`).
    enclitics: Vec<usize>,
    /// Parsed suffixes, in `ADDONS.LAT` order (the order they are tried).
    suffixes: Vec<SuffixData>,
    /// Each entry's meaning as the Ada tools hold it (parallel to `entries`;
    /// see [`dict::parse_with_ada_meanings`]).
    pub ada_means: Vec<String>,
    /// How many `UNIQUES.LAT` entries there are (the uniques are not yet used
    /// by the analysis).
    pub uniques_count: usize,
    /// The English-to-Latin index, built on first use.
    english: OnceLock<EnglishIndex>,
}

impl Db {
    /// Build the database and indexes from the four data-file contents
    /// (`INFLECTS.LAT`, `DICTLINE.GEN`, `ADDONS.LAT`, `UNIQUES.LAT`).
    ///
    /// # Errors
    /// The [`DataError`] of the first file that does not parse.
    ///
    /// ```
    /// use words_core::engine::Db;
    /// // Two first-declension endings, one noun, the `-que` enclitic, no uniques.
    /// let db: Db = Db::from_sources(
    ///     "N     1 1 NOM S C  1 1 a         X A\nN     1 1 GEN S C  2 2 ae        X A\n",
    ///     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\n",
    ///     "TACKON que\nX\n-que = and (enclitic, translated before attached word);\n",
    ///     "",
    /// )
    /// .expect("valid data");
    /// assert_eq!((db.inflections.len(), db.entries.len(), db.addons.len()), (2, 1, 1));
    ///
    /// assert!(Db::from_sources("N     1 1 NOM", "", "", "").is_err());
    /// ```
    pub fn from_sources(
        inflects_text: &str,
        dictline_text: &str,
        addons_text: &str,
        uniques_text: &str,
    ) -> Result<Self, DataError> {
        let inflections: Vec<InflectionRecord> = inflects::parse(inflects_text)?;
        let (entries, ada_means): (Vec<DictionaryEntry>, Vec<String>) =
            dict::parse_with_ada_meanings(dictline_text)?;
        let addons: Vec<AddonEntry> = addons::parse(addons_text)?;

        // `makeinfl` builds each ending's list by prepending as it reads the
        // file, so the Ada tries inflections of one ending in reverse file
        // order. That order decides which of two equal qualities survives
        // the dedup, so the indexes keep it.
        let mut ending_index: HashMap<String, Vec<usize>> = HashMap::new();
        let mut blank_inflections: Vec<usize> = Vec::new();
        for (i, inf) in inflections.iter().enumerate().rev() {
            if inf.ending.is_empty() {
                blank_inflections.push(i);
            } else {
                ending_index.entry(fold(&inf.ending)).or_default().push(i);
            }
        }

        let mut stem_index: HashMap<String, Vec<(usize, u8)>> = HashMap::new();
        for (e_idx, entry) in entries.iter().enumerate() {
            for (k, stem) in entry.stems.iter().enumerate() {
                if !stem.is_empty() {
                    stem_index
                        .entry(fold(stem))
                        .or_default()
                        .push((e_idx, (k + 1) as u8));
                }
            }
        }

        // Enclitic tackons in the fixed priority order the Ada uses.
        let enclitics: Vec<usize> = ["que", "ne", "ve", "est"]
            .iter()
            .filter_map(|&text: &&str| {
                addons
                    .iter()
                    .position(|a: &AddonEntry| a.kind == AddonKind::Tackon && a.text == text)
            })
            .collect();

        let suffixes: Vec<SuffixData> = addons
            .iter()
            .enumerate()
            .filter(|(_, a): &(usize, &AddonEntry)| a.kind == AddonKind::Suffix)
            .filter_map(|(i, a): (usize, &AddonEntry)| SuffixData::parse(i, a))
            .collect();

        Ok(Db {
            inflections,
            ending_index,
            blank_inflections,
            entries,
            stem_index,
            addons,
            enclitics,
            suffixes,
            ada_means,
            uniques_count: uniques::parse(uniques_text)?.len(),
            english: OnceLock::new(),
        })
    }

    /// How many (stem, entry) pairs the stem index holds: one per non-empty
    /// stem of each entry.
    ///
    /// ```
    /// # use words_core::engine::Db;
    /// # let db: Db = Db::from_sources(
    /// #     "N     1 1 NOM S C  1 1 a         X A\nN     1 1 GEN S C  2 2 ae        X A\n",
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\n",
    /// #     "TACKON que\nX\n-que = and (enclitic, translated before attached word);\n",
    /// #     "",
    /// # )
    /// # .expect("valid data");
    /// // `puell` is the entry's first and second stem.
    /// assert_eq!(db.stem_count(), 2);
    /// ```
    #[must_use]
    pub fn stem_count(&self) -> usize {
        self.stem_index.values().map(Vec::len).sum()
    }

    /// The English-to-Latin index (Ada `EWDSFILE.GEN`), built from the
    /// dictionary the first time it is needed.
    ///
    /// ```
    /// # use words_core::engine::Db;
    /// # let db: Db = Db::from_sources(
    /// #     "N     1 1 NOM S C  1 1 a         X A\nN     1 1 GEN S C  2 2 ae        X A\n",
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\n",
    /// #     "TACKON que\nX\n-que = and (enclitic, translated before attached word);\n",
    /// #     "",
    /// # )
    /// # .expect("valid data");
    /// // The null record the Ada file starts with, then "girl". The Ada `makeefil`
    /// // never writes its last run, so "maiden" is not in the index.
    /// assert_eq!(db.english().len(), 2);
    /// ```
    #[must_use]
    pub fn english(&self) -> &EnglishIndex {
        self.english
            .get_or_init(|| EnglishIndex::build(&self.entries, &self.ada_means))
    }

    /// The text the Ada `Search_English` prints for an English word, restricted
    /// to a part of speech (`PartOfSpeech::X` for any).
    ///
    /// ```
    /// use words_core::types::PartOfSpeech;
    /// # use words_core::engine::Db;
    /// # let db: Db = Db::from_sources(
    /// #     "N     1 1 NOM S C  1 1 a         X A\nN     1 1 GEN S C  2 2 ae        X A\n",
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\n",
    /// #     "TACKON que\nX\n-que = and (enclitic, translated before attached word);\n",
    /// #     "",
    /// # )
    /// # .expect("valid data");
    /// assert!(db.search_english("girl", PartOfSpeech::X).contains("puella, puellae"));
    /// assert_eq!(db.search_english("girl", PartOfSpeech::V), "No Match\n");
    /// assert_eq!(db.search_english("maiden", PartOfSpeech::X), "No Match\n");
    /// ```
    #[must_use]
    pub fn search_english(&self, word: &str, pofs: PartOfSpeech) -> String {
        self.english()
            .search(&self.entries, &self.ada_means, word, pofs)
    }

    /// Load the database from a directory holding the four data files.
    ///
    /// # Errors
    /// The I/O error of a file that cannot be read, or an `InvalidData` error
    /// carrying the [`DataError`] of one that does not parse.
    ///
    /// ```
    /// use words_core::engine::{self, Db};
    /// let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
    /// assert!(db.entries.len() > 39_000);
    /// assert!(Db::load_from_dir(std::path::Path::new("/nonexistent")).is_err());
    /// ```
    pub fn load_from_dir(dir: &Path) -> std::io::Result<Self> {
        let read =
            |name: &str| -> std::io::Result<String> { std::fs::read_to_string(dir.join(name)) };
        Self::from_sources(
            &read("INFLECTS.LAT")?,
            &read("DICTLINE.GEN")?,
            &read("ADDONS.LAT")?,
            &read("UNIQUES.LAT")?,
        )
        .map_err(|e: DataError| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
    }

    /// Candidate (stem, inflection) pairs for a word: the whole word against the
    /// blank endings, then every suffix of length 1..=7 against the ending index.
    fn run_inflections(&self, word: &str) -> Vec<(String, &InflectionRecord)> {
        let mut out: Vec<(String, &InflectionRecord)> = Vec::new();
        let n: usize = word.len();
        if n == 0 {
            return out;
        }
        if n <= MAX_STEM_SIZE {
            for &i in &self.blank_inflections {
                out.push((word.to_string(), &self.inflections[i]));
            }
        }
        for z in 1..=MAX_ENDING_SIZE.min(n) {
            if let Some(idxs) = self.ending_index.get(&fold(&word[n - z..])) {
                let stem: &str = &word[..n - z];
                if stem.len() <= MAX_STEM_SIZE {
                    for &i in idxs {
                        out.push((stem.to_string(), &self.inflections[i]));
                    }
                }
            }
        }
        out
    }

    /// Pair candidate inflections with dictionary stems that match in text, key,
    /// part of speech and declension, producing analyses (Ada `Reduce_Stem_List`,
    /// Regular restriction, no prefix/suffix).
    fn reduce(&self, sl: &[(String, &InflectionRecord)]) -> Vec<ParseRecord> {
        let mut out: Vec<ParseRecord> = Vec::new();
        for (stem, inf) in sl {
            let Some(hits) = self.stem_index.get(&fold(stem)) else {
                continue;
            };
            for &(e_idx, pdl_key) in hits {
                let part: &PartEntry = &self.entries[e_idx].part;
                let pdl_pos: PartOfSpeech = part.pos();

                // Regular restriction: skip packons and which=1 pronouns.
                match part {
                    PartEntry::Pack(_) => continue,
                    PartEntry::Pron(p) if p.decl.which == 1 => continue,
                    _ => {}
                }

                if !key_matches(pdl_key, inf.key, pdl_pos) || pdl_pos != eff_part(inf.qual.pos()) {
                    continue;
                }
                if let Some(qual) = merge_quality(part, pdl_key, inf) {
                    out.push(general_parse(stem, inf, qual, e_idx));
                }
            }
        }
        out
    }

    /// Analyze a single word (no enclitic handling), returning ordered, de-duped
    /// analyses — the Ada `Word`. If the direct dictionary search finds nothing,
    /// fall back to suffix application (the Ada "fixes" path).
    ///
    /// ```
    /// use words_core::records::{ParseRecord, Quality};
    /// use words_core::types::Case;
    /// # use words_core::engine::Db;
    /// # let db: Db = Db::from_sources(
    /// #     "N     1 1 NOM S C  1 1 a         X A\nN     1 1 GEN S C  2 2 ae        X A\n",
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\n",
    /// #     "TACKON que\nX\n-que = and (enclitic, translated before attached word);\n",
    /// #     "",
    /// # )
    /// # .expect("valid data");
    /// let parses: Vec<ParseRecord> = db.word("Puellae");
    /// assert_eq!(parses.len(), 1);
    /// assert_eq!((parses[0].stem.as_str(), parses[0].ir.ending.as_str()), ("puell", "ae"));
    /// assert!(matches!(parses[0].ir.qual, Quality::Noun(m) if m.case == Case::Gen));
    ///
    /// // No enclitic handling here: that is `analyze`.
    /// assert!(db.word("puellaque").is_empty());
    /// ```
    #[must_use]
    pub fn word(&self, raw: &str) -> Vec<ParseRecord> {
        let sl: Vec<(String, &InflectionRecord)> = self.run_inflections(&raw.to_lowercase());
        let mut pa: Vec<ParseRecord> = self.reduce(&sl);
        if !pa.is_empty() {
            order_stems(&mut pa);
            dedup_stems(&mut pa);
            return pa;
        }
        // No direct match: try suffixes. The suffix blocks are returned in
        // suffix order and are NOT globally reordered (matching the Ada, which
        // only orders the direct `Sss` results).
        self.apply_suffix(&sl)
    }

    /// Ada `Apply_Suffix`: for each suffix, strip it from the candidate stems,
    /// look the base up in the dictionary, transform the matched part to the
    /// suffix's target, and emit a SUFFIX line followed by the ordered results.
    fn apply_suffix(&self, sl: &[(String, &InflectionRecord)]) -> Vec<ParseRecord> {
        let mut out: Vec<ParseRecord> = Vec::new();
        for sfx in &self.suffixes {
            let mut results: Vec<ParseRecord> = Vec::new();
            for (stem, inf) in sl {
                let Some(base) = sfx.subtract(stem) else {
                    continue;
                };
                let Some(hits) = self.stem_index.get(&fold(&base)) else {
                    continue;
                };
                for &(e_idx, key) in hits {
                    let part: &PartEntry = &self.entries[e_idx].part;
                    if !pos_le(part.pos(), sfx.root)
                        || !key_matches(key, sfx.root_key, part.pos())
                        || !key_matches(sfx.target_key, inf.key, sfx.target.pos())
                        || sfx.target.pos() != eff_part(inf.qual.pos())
                    {
                        continue;
                    }
                    if let Some(qual) = merge_quality(&sfx.target, sfx.target_key, inf) {
                        results.push(general_parse(stem, inf, qual, e_idx));
                    }
                }
            }
            if !results.is_empty() {
                order_stems(&mut results);
                dedup_stems(&mut results);
                out.push(addon_parse(&sfx.fix, Quality::Suffix, sfx.addon_idx));
                out.extend(results);
            }
        }
        out
    }

    /// Analyze a word including enclitic (`-que`/`-ne`/`-ve`/`-est`) handling —
    /// the Ada `Word` followed by `Enclitic`. On a hit the tackon analysis is
    /// prepended, then the base-word analyses follow.
    ///
    /// ```
    /// use words_core::records::{ParseRecord, Quality};
    /// # use words_core::engine::Db;
    /// # let db: Db = Db::from_sources(
    /// #     "N     1 1 NOM S C  1 1 a         X A\nN     1 1 GEN S C  2 2 ae        X A\n",
    /// #     "puell              puell                                                    N      1 1 F P          X X X B O girl; maiden;\n",
    /// #     "TACKON que\nX\n-que = and (enclitic, translated before attached word);\n",
    /// #     "",
    /// # )
    /// # .expect("valid data");
    /// let parses: Vec<ParseRecord> = db.analyze("puellaque");
    /// assert_eq!((parses[0].ir.qual, parses[0].stem.as_str()), (Quality::Tackon, "que"));
    /// assert_eq!(parses[1].ir.ending, "a");
    ///
    /// // A word that ends in an enclitic's letters but parses without it keeps
    /// // its own analysis, and one that parses neither way has none.
    /// assert_eq!(db.analyze("puella").len(), 1);
    /// assert!(db.analyze("que").is_empty());
    /// ```
    #[must_use]
    pub fn analyze(&self, raw: &str) -> Vec<ParseRecord> {
        let pa: Vec<ParseRecord> = self.word(raw);
        let w: String = raw.to_lowercase();

        // If the plain word already parsed, only `que` is retried; else all four.
        let limit: usize = if pa.is_empty() {
            self.enclitics.len()
        } else {
            1
        };
        for &addon_idx in self.enclitics.iter().take(limit) {
            let tackon: &str = &self.addons[addon_idx].text;
            if let Some(base) = subtract_tackon(&w, tackon) {
                let base_pa: Vec<ParseRecord> = self.word(&base);
                if !base_pa.is_empty() {
                    let mut combined: Vec<ParseRecord> =
                        vec![addon_parse(tackon, Quality::Tackon, addon_idx)];
                    combined.extend(base_pa);
                    return combined;
                }
            }
        }
        pa
    }
}

/// Strip a trailing enclitic tackon, returning the base word if it was present
/// and leaves a non-empty remainder (Ada `Subtract_Tackon`).
fn subtract_tackon(word: &str, tackon: &str) -> Option<String> {
    if !tackon.is_empty() && word.len() > tackon.len() && word.ends_with(tackon) {
        Some(word[..word.len() - tackon.len()].to_string())
    } else {
        None
    }
}

/// Build the merged analysis quality for a dictionary part + candidate
/// inflection, or `None` if the declension/gender/comparison guards reject it.
fn merge_quality(part: &PartEntry, pdl_key: u8, inf: &InflectionRecord) -> Option<Quality> {
    /// Gender containment as redefined locally inside `Reduce_Stem_List`:
    /// true if `right == left`, or `right == C` with `left /= N`, or `right == X`.
    fn gender_le(left: Gender, right: Gender) -> bool {
        right == left || (right == Gender::C && left != Gender::N) || right == Gender::X
    }

    match (part, &inf.qual) {
        (PartEntry::Noun(n), Quality::Noun(m)) => {
            if decn_le(n.decl, m.decl) && gender_le(n.gender, m.gender) {
                Some(Quality::Noun(NounMorph {
                    decl: n.decl,
                    case: m.case,
                    number: m.number,
                    gender: n.gender,
                }))
            } else {
                None
            }
        }
        (PartEntry::Pron(p), Quality::Pron(m)) => {
            if decn_le(p.decl, m.decl) {
                Some(Quality::Pron(NounMorph {
                    decl: p.decl,
                    case: m.case,
                    number: m.number,
                    gender: m.gender,
                }))
            } else {
                None
            }
        }
        (PartEntry::Adj(a), Quality::Adj(m)) => {
            let comp_ok: bool = comparison_le(m.comparison, a.co)
                || m.comparison == Comparison::X
                || a.co == Comparison::X;
            if decn_le(a.decl, m.decl) && comp_ok {
                let com: Comparison =
                    if matches!(a.co, Comparison::Pos | Comparison::Comp | Comparison::Super) {
                        a.co
                    } else {
                        adj_comp_from_key(pdl_key)
                    };
                Some(Quality::Adj(AdjMorph {
                    decl: a.decl,
                    case: m.case,
                    number: m.number,
                    gender: m.gender,
                    comparison: com,
                }))
            } else {
                None
            }
        }
        (PartEntry::Num(nn), Quality::Num(m)) => {
            if decn_le(nn.decl, m.decl) && pdl_key == inf.key {
                let sort: NumeralSort = if nn.sort == NumeralSort::X {
                    num_sort_from_key(pdl_key)
                } else {
                    nn.sort
                };
                Some(Quality::Num(NumMorph {
                    decl: nn.decl,
                    case: m.case,
                    number: m.number,
                    gender: m.gender,
                    sort,
                }))
            } else {
                None
            }
        }
        (PartEntry::Adv(co), Quality::Adv(m)) => {
            if comparison_le(*co, *m) || *m == Comparison::X || *co == Comparison::X {
                let com: Comparison =
                    if matches!(co, Comparison::Pos | Comparison::Comp | Comparison::Super) {
                        *co
                    } else {
                        adv_comp_from_key(pdl_key)
                    };
                Some(Quality::Adv(com))
            } else {
                None
            }
        }
        (PartEntry::Verb(v), Quality::Verb(m)) => {
            if decn_le(v.con, m.con) {
                Some(Quality::Verb(VerbMorph {
                    con: v.con,
                    tvm: m.tvm,
                    person: m.person,
                    number: m.number,
                }))
            } else {
                None
            }
        }
        (PartEntry::Verb(v), Quality::Vpar(m)) => {
            if decn_le(v.con, m.con) {
                Some(Quality::Vpar(VparMorph {
                    con: v.con,
                    case: m.case,
                    number: m.number,
                    gender: m.gender,
                    tvm: m.tvm,
                }))
            } else {
                None
            }
        }
        (PartEntry::Verb(v), Quality::Supine(m)) => {
            if decn_le(v.con, m.decl) {
                Some(Quality::Supine(NounMorph {
                    decl: v.con,
                    case: m.case,
                    number: m.number,
                    gender: m.gender,
                }))
            } else {
                None
            }
        }
        (PartEntry::Prep(obj), Quality::Prep(c)) => {
            if obj == c {
                Some(Quality::Prep(*c))
            } else {
                None
            }
        }
        (PartEntry::Conj, Quality::Conj) => Some(Quality::Conj),
        (PartEntry::Interj, Quality::Interj) => Some(Quality::Interj),
        _ => None,
    }
}

/// The intra-POS ordering tuple for the Ada `Quality_Record "<"`.
fn qual_sort_key(q: &Quality) -> (u8, Vec<u8>) {
    let sub: Vec<u8> = match q {
        Quality::Noun(m) | Quality::Pron(m) | Quality::Pack(m) | Quality::Supine(m) => vec![
            m.decl.which,
            m.decl.var,
            m.number.ord(),
            m.case.ord(),
            m.gender.ord(),
        ],
        Quality::Adj(m) => vec![
            m.decl.which,
            m.decl.var,
            m.number.ord(),
            m.case.ord(),
            m.gender.ord(),
            m.comparison.ord(),
        ],
        Quality::Num(m) => vec![
            m.decl.which,
            m.decl.var,
            m.number.ord(),
            m.case.ord(),
            m.gender.ord(),
            m.sort.ord(),
        ],
        Quality::Adv(c) => vec![c.ord()],
        Quality::Verb(m) => vec![
            m.con.which,
            m.con.var,
            m.number.ord(),
            m.tvm.tense.ord(),
            m.tvm.voice.ord(),
            m.tvm.mood.ord(),
            m.person,
        ],
        Quality::Vpar(m) => vec![
            m.con.which,
            m.con.var,
            m.number.ord(),
            m.case.ord(),
            m.gender.ord(),
        ],
        Quality::Prep(c) => vec![c.ord()],
        _ => vec![],
    };
    (q.pos().ord(), sub)
}

/// Ada `Quality_Record "<"` (`Inflections_Package`).
pub(crate) fn qual_less(left: &Quality, right: &Quality) -> bool {
    qual_sort_key(left) < qual_sort_key(right)
}

/// Ada `Order_Stems`: sort by (MNPC, ending size, quality, dictionary kind),
/// ascending. A stable sort reproduces the Ada bubble sort for records the
/// comparator treats as equal.
fn order_stems(pa: &mut [ParseRecord]) {
    pa.sort_by(|a: &ParseRecord, b: &ParseRecord| {
        (
            a.mnpc,
            a.ir.ending.len(),
            qual_sort_key(&a.ir.qual),
            a.dict_kind.ord(),
        )
            .cmp(&(
                b.mnpc,
                b.ir.ending.len(),
                qual_sort_key(&b.ir.qual),
                b.dict_kind.ord(),
            ))
    });
}

/// Ada `Array_Stems`: drop consecutive records with the same quality and MNPC.
fn dedup_stems(pa: &mut Vec<ParseRecord>) {
    pa.dedup_by(|a: &mut ParseRecord, b: &mut ParseRecord| {
        a.ir.qual == b.ir.qual && a.mnpc == b.mnpc
    });
}
