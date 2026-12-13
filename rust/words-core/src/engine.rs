//! The analysis engine: load the data into in-memory indexes, then for an input
//! word try every stem/ending split, match endings against the inflection table
//! and stems against the dictionary, and assemble the surviving analyses.
//!
//! This ports the common path of the Ada `word_package.adb` (`Run_Inflections`,
//! `Search_Dictionaries`, `Reduce_Stem_List`, `Order_Stems`, `Array_Stems`) and
//! the enclitic handling of `parse.adb`, parsing the shipped text data directly
//! instead of the binary stem/index files. Prefix/suffix application, syncope and
//! `tricks` are not yet ported (later milestones).

use std::collections::HashMap;

use crate::data::addons::{AddonEntry, AddonKind};
use crate::data::{addons, dict, inflects, DataError};
use crate::records::{
    AdjMorph, AdjectiveEntry, DictionaryEntry, InflectionRecord, NounEntry, NounMorph, NumMorph,
    NumeralEntry, ParseRecord, PartEntry, PronounEntry, Quality, VerbEntry, VerbMorph, VparMorph,
};
use crate::types::{
    Comparison, Decn, DictionaryKind, Gender, NounKind, NumeralSort, PartOfSpeech, PronounKind,
    VerbKind,
};

/// Fold a string to the canonical form used for matching: lower-case, with
/// `v`→`u` and `j`→`i` (mirrors the Ada `Equ`/`First_Two` letter folding).
pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c.to_ascii_lowercase() {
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

/// Gender containment as redefined locally inside `Reduce_Stem_List`:
/// true if `right == left`, or `right == C` with `left /= N`, or `right == X`.
fn gender_le(left: Gender, right: Gender) -> bool {
    right == left || (right == Gender::C && left != Gender::N) || right == Gender::X
}

/// Comparison containment, Ada `"<=" (Comparison_Type)`: `right == left` or
/// `right == X`.
fn comparison_le(left: Comparison, right: Comparison) -> bool {
    right == left || right == Comparison::X
}

/// Stem-key containment as redefined locally inside `Reduce_Stem_List`:
/// `right == left` or `right == 0`.
fn key_le(left: u8, right: u8) -> bool {
    right == left || right == 0
}

/// Part-of-speech containment, Ada `"<=" (Part_Of_Speech_Type)`:
/// `right == left`, or `left == Pack && right == Pron`, or `right == X`.
pub(crate) fn pos_le(left: PartOfSpeech, right: PartOfSpeech) -> bool {
    right == left
        || (left == PartOfSpeech::Pack && right == PartOfSpeech::Pron)
        || right == PartOfSpeech::X
}

/// Does `key` (a dictionary stem key) satisfy a suffix's root-key requirement?
fn root_key_ok(key: u8, root_key: u8, pos: PartOfSpeech) -> bool {
    key_le(key, root_key)
        || (key == 0
            && matches!(pos, PartOfSpeech::N | PartOfSpeech::Adj | PartOfSpeech::V)
            && (root_key == 1 || root_key == 2))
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

/// Parse token `i` as `T`, or `None` if absent/invalid.
fn tok_at<T: std::str::FromStr>(tokens: &[&str], i: usize) -> Option<T> {
    tokens.get(i)?.parse().ok()
}

/// A `Decn` from tokens `i` and `i+1`.
fn decn_at(tokens: &[&str], i: usize) -> Option<Decn> {
    Some(Decn::new(tok_at(tokens, i)?, tok_at(tokens, i + 1)?))
}

/// Parse a part-of-speech entry from `POS <fields…>` tokens (the shape of a
/// suffix target), returning the matching [`PartEntry`].
fn part_from_tokens(tokens: &[&str]) -> Option<PartEntry> {
    let pos: PartOfSpeech = tokens.first()?.parse().ok()?;
    let part: PartEntry = match pos {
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
            value: tok_at::<u8>(tokens, 4).map(u16::from).unwrap_or(0),
        }),
        PartOfSpeech::Adv => PartEntry::Adv(tok_at::<Comparison>(tokens, 1).unwrap_or_default()),
        PartOfSpeech::V => PartEntry::Verb(VerbEntry {
            con: decn_at(tokens, 1)?,
            kind: tok_at::<VerbKind>(tokens, 3).unwrap_or_default(),
        }),
        _ => return None,
    };
    Some(part)
}

/// Parse a suffix addon's entry-fields line: `Root RootKey TargetPOS <fields…>
/// TargetKey`.
fn parse_suffix(addon_idx: usize, addon: &AddonEntry) -> Option<SuffixData> {
    let tokens: Vec<&str> = addon.entry_line.split_whitespace().collect();
    if tokens.len() < 4 {
        return None;
    }
    let root: PartOfSpeech = tokens[0].parse().ok()?;
    let root_key: u8 = tokens[1].parse().ok()?;
    let target_key: u8 = tokens[tokens.len() - 1].parse().ok()?;
    let target: PartEntry = part_from_tokens(&tokens[2..tokens.len() - 1])?;
    let connect: Option<char> = addon.connect.chars().next();
    Some(SuffixData {
        addon_idx,
        fix: addon.text.clone(),
        connect,
        root,
        root_key,
        target,
        target_key,
    })
}

/// Strip a suffix from a candidate stem, returning the base stem (which keeps the
/// connect character) if it was present — Ada `Subtract_Suffix`.
fn subtract_suffix(stem: &str, sfx: &SuffixData) -> Option<String> {
    let z: usize = sfx.fix.len();
    if stem.len() <= z {
        return None;
    }
    let tail: &str = &stem[stem.len() - z..];
    if fold(tail) != fold(&sfx.fix) {
        return None;
    }
    if let Some(connect) = sfx.connect {
        let before: char = stem[..stem.len() - z].chars().next_back()?;
        if before != connect {
            return None;
        }
    }
    Some(stem[..stem.len() - z].to_string())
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
    english: std::sync::OnceLock<crate::english::EnglishIndex>,
}

impl Db {
    /// Build the database and indexes from the four data-file contents.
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
        let uniques_count: usize = crate::data::uniques::parse(uniques_text)?.len();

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
            .filter_map(|&text| {
                addons
                    .iter()
                    .position(|a| a.kind == AddonKind::Tackon && a.text == text)
            })
            .collect();

        let suffixes: Vec<SuffixData> = addons
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == AddonKind::Suffix)
            .filter_map(|(i, a)| parse_suffix(i, a))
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
            uniques_count,
            english: std::sync::OnceLock::new(),
        })
    }

    /// How many (stem, entry) pairs the stem index holds.
    pub fn stem_count(&self) -> usize {
        self.stem_index.values().map(Vec::len).sum()
    }

    /// The English-to-Latin index (Ada `EWDSFILE.GEN`), built from the
    /// dictionary the first time it is needed.
    pub fn english(&self) -> &crate::english::EnglishIndex {
        self.english
            .get_or_init(|| crate::english::EnglishIndex::build(&self.entries, &self.ada_means))
    }

    /// The text the Ada `Search_English` prints for an English word, restricted
    /// to a part of speech (`PartOfSpeech::X` for any).
    pub fn search_english(&self, word: &str, pofs: PartOfSpeech) -> String {
        self.english()
            .search(&self.entries, &self.ada_means, word, pofs)
    }

    /// Load the database from a directory holding the four data files.
    pub fn load_from_dir(dir: &std::path::Path) -> std::io::Result<Self> {
        let read = |name: &str| std::fs::read_to_string(dir.join(name));
        let inflects_text: String = read("INFLECTS.LAT")?;
        let dictline_text: String = read("DICTLINE.GEN")?;
        let addons_text: String = read("ADDONS.LAT")?;
        let uniques_text: String = read("UNIQUES.LAT")?;
        Self::from_sources(&inflects_text, &dictline_text, &addons_text, &uniques_text)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
    }

    /// Candidate (stem, inflection) pairs for a word: the whole word against the
    /// blank endings, then every suffix of length 1..=7 against the ending index.
    fn run_inflections(&self, word: &str) -> Vec<(String, &InflectionRecord)> {
        let mut out: Vec<(String, &InflectionRecord)> = Vec::new();
        let n: usize = word.len();
        if n == 0 {
            return out;
        }
        if n <= crate::types::MAX_STEM_SIZE {
            for &i in &self.blank_inflections {
                out.push((word.to_string(), &self.inflections[i]));
            }
        }
        let max_z: usize = crate::types::MAX_ENDING_SIZE.min(n);
        for z in 1..=max_z {
            let ending: &str = &word[n - z..];
            if let Some(idxs) = self.ending_index.get(&fold(ending)) {
                let stem: &str = &word[..n - z];
                if stem.len() <= crate::types::MAX_STEM_SIZE {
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

                let inf_pos: PartOfSpeech = inf.qual.pos();
                let key_ok: bool = key_le(pdl_key, inf.key)
                    || (pdl_key == 0
                        && matches!(
                            pdl_pos,
                            PartOfSpeech::N | PartOfSpeech::Adj | PartOfSpeech::V
                        )
                        && (inf.key == 1 || inf.key == 2));
                if !key_ok {
                    continue;
                }
                if pdl_pos != eff_part(inf_pos) {
                    continue;
                }

                let Some(qual) = merge_quality(part, pdl_key, inf) else {
                    continue;
                };
                out.push(ParseRecord {
                    stem: stem.clone(),
                    ir: InflectionRecord {
                        qual,
                        key: inf.key,
                        ending: inf.ending.clone(),
                        age: inf.age,
                        freq: inf.freq,
                    },
                    dict_kind: DictionaryKind::General,
                    mnpc: e_idx,
                });
            }
        }
        out
    }

    /// Analyze a single word (no enclitic handling), returning ordered, de-duped
    /// analyses — the Ada `Word`. If the direct dictionary search finds nothing,
    /// fall back to suffix application (the Ada "fixes" path).
    pub fn word(&self, raw: &str) -> Vec<ParseRecord> {
        let w: String = raw.to_lowercase();
        let sl = self.run_inflections(&w);
        let mut pa = self.reduce(&sl);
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
                let Some(base) = subtract_suffix(stem, sfx) else {
                    continue;
                };
                let Some(hits) = self.stem_index.get(&fold(&base)) else {
                    continue;
                };
                for &(e_idx, key) in hits {
                    let part: &PartEntry = &self.entries[e_idx].part;
                    if !pos_le(part.pos(), sfx.root) || !root_key_ok(key, sfx.root_key, part.pos())
                    {
                        continue;
                    }
                    let tpos: PartOfSpeech = sfx.target.pos();
                    let key_ok: bool = key_le(sfx.target_key, inf.key)
                        || (sfx.target_key == 0
                            && matches!(
                                tpos,
                                PartOfSpeech::N | PartOfSpeech::Adj | PartOfSpeech::V
                            )
                            && (inf.key == 1 || inf.key == 2));
                    if !key_ok || tpos != eff_part(inf.qual.pos()) {
                        continue;
                    }
                    let Some(qual) = merge_quality(&sfx.target, sfx.target_key, inf) else {
                        continue;
                    };
                    results.push(ParseRecord {
                        stem: stem.clone(),
                        ir: InflectionRecord {
                            qual,
                            key: inf.key,
                            ending: inf.ending.clone(),
                            age: inf.age,
                            freq: inf.freq,
                        },
                        dict_kind: DictionaryKind::General,
                        mnpc: e_idx,
                    });
                }
            }
            if !results.is_empty() {
                order_stems(&mut results);
                dedup_stems(&mut results);
                out.push(ParseRecord {
                    stem: sfx.fix.clone(),
                    ir: InflectionRecord {
                        qual: Quality::Suffix,
                        key: 0,
                        ending: String::new(),
                        age: crate::types::Age::X,
                        freq: crate::types::Frequency::X,
                    },
                    dict_kind: DictionaryKind::Addons,
                    mnpc: sfx.addon_idx,
                });
                out.extend(results);
            }
        }
        out
    }

    /// Analyze a word including enclitic (`-que`/`-ne`/`-ve`/`-est`) handling —
    /// the Ada `Word` followed by `Enclitic`. On a hit the tackon analysis is
    /// prepended, then the base-word analyses follow.
    pub fn analyze(&self, raw: &str) -> Vec<ParseRecord> {
        let pa = self.word(raw);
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
                let base_pa = self.word(&base);
                if !base_pa.is_empty() {
                    let tackon_pr = ParseRecord {
                        stem: tackon.to_string(),
                        ir: InflectionRecord {
                            qual: Quality::Tackon,
                            key: 0,
                            ending: String::new(),
                            age: crate::types::Age::X,
                            freq: crate::types::Frequency::X,
                        },
                        dict_kind: DictionaryKind::Addons,
                        mnpc: addon_idx,
                    };
                    let mut combined: Vec<ParseRecord> = Vec::with_capacity(base_pa.len() + 1);
                    combined.push(tackon_pr);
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
            let ok: bool = comparison_le(*co, *m) || *m == Comparison::X || *co == Comparison::X;
            if ok {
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
    let pos: u8 = q.pos().ord();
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
    (pos, sub)
}

/// Ada `Quality_Record "<"` (`Inflections_Package`).
pub(crate) fn qual_less(left: &Quality, right: &Quality) -> bool {
    qual_sort_key(left) < qual_sort_key(right)
}

/// Ada `Order_Stems`: sort by (MNPC, ending size, quality, dictionary kind),
/// ascending. A stable sort reproduces the Ada bubble sort for records the
/// comparator treats as equal.
fn order_stems(pa: &mut [ParseRecord]) {
    pa.sort_by(|a, b| {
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
    pa.dedup_by(|a, b| a.ir.qual == b.ir.qual && a.mnpc == b.mnpc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_folds_u_v_and_i_j() {
        assert_eq!(fold("VIR"), "uir");
        assert_eq!(fold("jam"), "iam");
    }

    #[test]
    fn subtract_tackon_strips_que() {
        assert_eq!(
            subtract_tackon("multusque", "que"),
            Some("multus".to_string())
        );
        assert_eq!(subtract_tackon("multa", "que"), None);
    }
}
