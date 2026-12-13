//! Output formatting, ported from the Ada `list_package.adb` (the default
//! configuration: dictionary forms on, dictionary codes on, Pearse codes off,
//! meanings on) and `support_utils-dictionary_form.adb`.
//!
//! [`format_word`] turns a word's ordered analyses into the exact text the Ada
//! `bin/words` prints (modulo trailing whitespace, which the fixture harness
//! ignores with `diff -Z`). Each output line here is right-trimmed.

use crate::engine::Db;
use crate::records::{
    AdjMorph, DictionaryEntry, InflectionRecord, NounMorph, NumMorph, ParseRecord, PartEntry,
    Quality, VerbMorph, VparMorph,
};
use crate::types::{Age, Comparison, Decn, Frequency, PartOfSpeech, VerbKind};

// Field widths (= longest token of each enum / Ada `'Width`).
const W_POS: usize = 6;
const W_CASE: usize = 3;
const W_NUMBER: usize = 1;
const W_GENDER: usize = 1;
const W_COMPARISON: usize = 5;
const W_TENSE: usize = 4;
const W_VOICE: usize = 7;
const W_MOOD: usize = 3;
const W_SORT: usize = 6;
const W_PERSON: usize = 1;
/// Quality_Record_IO.Default_Width = POS'Width + 1 + Vpar_Record width.
const W_QUALITY: usize = 35;

/// Left-justify `tok` in `width` columns (space-padded; never truncates).
fn pad(tok: &str, width: usize) -> String {
    let mut s: String = String::from(tok);
    while s.len() < width {
        s.push(' ');
    }
    s
}

fn fmt_decn(d: Decn) -> String {
    format!("{} {}", d.which, d.var)
}

/// Inflection-table Age words (`Inflection_Age`).
fn inflection_age(a: Age) -> &'static str {
    match a {
        Age::X => "Always  ",
        Age::A => "Archaic ",
        Age::B => "Early   ",
        Age::C => "Classic ",
        Age::D => "Late    ",
        Age::E => "Later   ",
        Age::F => "Medieval",
        Age::G => "Scholar ",
        Age::H => "Modern  ",
    }
}

/// Inflection-table Frequency words (`Inflection_Frequency`).
fn inflection_frequency(f: Frequency) -> &'static str {
    match f {
        Frequency::X => "        ",
        Frequency::A => "mostfreq",
        Frequency::B => "sometime",
        Frequency::C => "uncommon",
        Frequency::D => "infreq  ",
        Frequency::E => "rare    ",
        Frequency::F => "veryrare",
        Frequency::I => "inscript",
        Frequency::M => "        ",
        Frequency::N => "        ",
    }
}

/// Dictionary Age words (`Dictionary_Age`).
fn dictionary_age(a: Age) -> &'static str {
    match a {
        Age::X => "        ",
        Age::A => "Archaic ",
        Age::B => "Early   ",
        Age::C => "Classic ",
        Age::D => "Late    ",
        Age::E => "Later   ",
        Age::F => "Medieval",
        Age::G => "NeoLatin",
        Age::H => "Modern  ",
    }
}

/// Dictionary Frequency words (`Dictionary_Frequency`).
fn dictionary_frequency(f: Frequency) -> &'static str {
    match f {
        Frequency::X => "        ",
        Frequency::A => "veryfreq",
        Frequency::B => "frequent",
        Frequency::C => "common  ",
        Frequency::D => "lesser  ",
        Frequency::E => "uncommon",
        Frequency::F => "veryrare",
        Frequency::I => "inscript",
        Frequency::M => "graffiti",
        Frequency::N => "Pliny   ",
    }
}

/// The quality string (part of speech + morphology) left-justified in
/// [`W_QUALITY`] columns, matching `Quality_Record_IO.Put`.
fn format_quality(q: &Quality) -> String {
    let mut s: String = pad(q.pos().token(), W_POS);
    s.push(' ');
    s.push_str(&features(q));
    pad(&s, W_QUALITY)
}

/// The morphology tokens for a quality (what follows the part of speech), with
/// internal column spacing but no surrounding padding — e.g. `"1 1 NOM S F"`.
/// Useful for a structured consumer (the C ABI serializes this).
pub fn features(q: &Quality) -> String {
    let mut s: String = String::new();
    match q {
        Quality::Noun(m) | Quality::Pron(m) | Quality::Pack(m) | Quality::Supine(m) => {
            noun_morph(&mut s, m);
        }
        Quality::Adj(m) => adj_morph(&mut s, m),
        Quality::Num(m) => num_morph(&mut s, m),
        Quality::Adv(c) => s.push_str(&pad(c.token(), W_COMPARISON)),
        Quality::Verb(m) => verb_morph(&mut s, m),
        Quality::Vpar(m) => vpar_morph(&mut s, m),
        Quality::Prep(c) => s.push_str(&pad(c.token(), W_CASE)),
        Quality::X
        | Quality::Conj
        | Quality::Interj
        | Quality::Tackon
        | Quality::Prefix
        | Quality::Suffix => {}
    }
    s.trim_end().to_string()
}

fn noun_morph(s: &mut String, m: &NounMorph) {
    s.push_str(&fmt_decn(m.decl));
    s.push(' ');
    s.push_str(&pad(m.case.token(), W_CASE));
    s.push(' ');
    s.push_str(&pad(m.number.token(), W_NUMBER));
    s.push(' ');
    s.push_str(&pad(m.gender.token(), W_GENDER));
}

fn adj_morph(s: &mut String, m: &AdjMorph) {
    s.push_str(&fmt_decn(m.decl));
    s.push(' ');
    s.push_str(&pad(m.case.token(), W_CASE));
    s.push(' ');
    s.push_str(&pad(m.number.token(), W_NUMBER));
    s.push(' ');
    s.push_str(&pad(m.gender.token(), W_GENDER));
    s.push(' ');
    s.push_str(&pad(m.comparison.token(), W_COMPARISON));
}

fn num_morph(s: &mut String, m: &NumMorph) {
    s.push_str(&fmt_decn(m.decl));
    s.push(' ');
    s.push_str(&pad(m.case.token(), W_CASE));
    s.push(' ');
    s.push_str(&pad(m.number.token(), W_NUMBER));
    s.push(' ');
    s.push_str(&pad(m.gender.token(), W_GENDER));
    s.push(' ');
    s.push_str(&pad(m.sort.token(), W_SORT));
}

fn verb_morph(s: &mut String, m: &VerbMorph) {
    s.push_str(&fmt_decn(m.con));
    s.push(' ');
    s.push_str(&tvm_str(m.tvm.tense, m.tvm.voice, m.tvm.mood));
    s.push(' ');
    s.push_str(&pad(&m.person.to_string(), W_PERSON));
    s.push(' ');
    s.push_str(&pad(m.number.token(), W_NUMBER));
}

fn vpar_morph(s: &mut String, m: &VparMorph) {
    s.push_str(&fmt_decn(m.con));
    s.push(' ');
    s.push_str(&pad(m.case.token(), W_CASE));
    s.push(' ');
    s.push_str(&pad(m.number.token(), W_NUMBER));
    s.push(' ');
    s.push_str(&pad(m.gender.token(), W_GENDER));
    s.push(' ');
    s.push_str(&tvm_str(m.tvm.tense, m.tvm.voice, m.tvm.mood));
}

fn tvm_str(
    tense: crate::types::Tense,
    voice: crate::types::Voice,
    mood: crate::types::Mood,
) -> String {
    let mut s: String = pad(tense.token(), W_TENSE);
    s.push(' ');
    s.push_str(&pad(voice.token(), W_VOICE));
    s.push(' ');
    s.push_str(&pad(mood.token(), W_MOOD));
    s
}

/// Byte offsets of the Voice field within the quality string, for the deponent
/// passive-blanking (Ada `Print_Modified_Qual`).
fn voice_blank(qual: &Quality, s: &mut str) {
    // Verb: POS(6)+1 + Decn(3)+1 + Tense(4)+1 = 16 .. +Voice(7) = 23
    // Vpar: ... + Case(3)+1 + Number(1)+1 + Gender(1)+1 = 24 .. 31
    let (start, end): (usize, usize) = match qual {
        Quality::Verb(_) => (16, 23),
        Quality::Vpar(_) => (24, 31),
        _ => return,
    };
    // Safe: ASCII string, blanks are spaces.
    unsafe {
        let bytes = s.as_bytes_mut();
        let stop: usize = end.min(bytes.len());
        if start < stop {
            for b in &mut bytes[start..stop] {
                *b = b' ';
            }
        }
    }
}

/// Format one inflection line (Pearse codes off), right-trimmed.
fn format_inflection(pr: &ParseRecord, entry: Option<&DictionaryEntry>) -> String {
    let mut line: String = pr.stem.clone();
    if !pr.ir.ending.is_empty() {
        line.push('.');
        line.push_str(&pr.ir.ending);
    }
    // Set_Col(22): the quality starts at column 22 (index 21).
    line = pad(&line, 21);

    let mut qual_str: String = format_quality(&pr.ir.qual);
    // Deponent verbs blank the voice field in finite/participle forms.
    if let Some(e) = entry {
        if let PartEntry::Verb(v) = &e.part {
            if v.kind == VerbKind::Dep {
                let blank: bool = match &pr.ir.qual {
                    Quality::Verb(m) => matches!(
                        m.tvm.mood,
                        crate::types::Mood::Ind
                            | crate::types::Mood::Sub
                            | crate::types::Mood::Imp
                            | crate::types::Mood::Inf
                    ),
                    Quality::Vpar(m) => m.tvm.mood == crate::types::Mood::Ppl,
                    _ => false,
                };
                if blank {
                    voice_blank(&pr.ir.qual, &mut qual_str);
                }
            }
        }
    }
    line.push_str(&qual_str);

    // Inflection flags: age if /= X, frequency if >= C.
    if pr.ir.age != Age::X && !inflection_age(pr.ir.age).trim().is_empty() {
        line.push_str("  ");
        line.push_str(inflection_age(pr.ir.age));
    }
    if freq_ge(pr.ir.freq, Frequency::C) && !inflection_frequency(pr.ir.freq).trim().is_empty() {
        line.push_str("  ");
        line.push_str(inflection_frequency(pr.ir.freq));
    }
    // Trailing padding is significant: the fixture compares with `diff -Z` on
    // diffutils 3.12, which does NOT collapse "trailing spaces" vs "none".
    line
}

/// Frequency ordinal comparison (`>=`).
fn freq_ge(a: Frequency, b: Frequency) -> bool {
    a.ord() >= b.ord()
}

/// Remove leading/trailing `|` bars and surrounding whitespace (Ada `Trim_Bar`).
fn trim_bar(s: &str) -> String {
    s.trim_matches('|').trim().to_string()
}

/// A meaning cleaned of its `|` bars and surrounding whitespace, but not
/// truncated to the display width — for structured consumers (the C ABI).
pub fn clean_meaning(raw: &str) -> String {
    trim_bar(raw)
}

/// Meaning line: `Trim(Head(Trim_Bar(raw), 79))` (stdout limit), right-trimmed.
fn format_meaning(raw: &str) -> String {
    let trimmed: String = trim_bar(raw);
    trimmed
        .chars()
        .take(79)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The dictionary-form line (form + flags + age/frequency words), right-trimmed,
/// or `None` if there is no form to show.
fn format_form(entry: &DictionaryEntry) -> String {
    let form: String = dictionary_form(entry);
    let mut line: String = String::new();
    if !form.is_empty() {
        line.push_str(&form);
        line.push_str("  ");
    }
    // Dictionary codes (flags) — on by default; skipped for affix parts of speech.
    if !matches!(
        entry.part.pos(),
        PartOfSpeech::Tackon | PartOfSpeech::Prefix | PartOfSpeech::Suffix
    ) {
        let t = &entry.tran;
        line.push_str(" [");
        line.push_str(t.age.token());
        line.push_str(t.area.token());
        line.push_str(t.geo.token());
        line.push_str(t.freq.token());
        line.push_str(t.source.token());
        line.push_str("]  ");
    }
    // Dictionary flags words: age if /= X, frequency if >= D.
    if !dictionary_age(entry.tran.age).trim().is_empty() {
        line.push_str("  ");
        line.push_str(dictionary_age(entry.tran.age).trim());
    }
    if freq_ge(entry.tran.freq, Frequency::D)
        && !dictionary_frequency(entry.tran.freq).trim().is_empty()
    {
        line.push_str("  ");
        line.push_str(dictionary_frequency(entry.tran.freq).trim());
    }
    // Trailing "]  " padding is significant (see format_inflection).
    line
}

// ---- Dictionary_Form (lemma reconstruction) --------------------------------

const FST: [&str; 5] = ["1st", "2nd", "3rd", "4th", "5th"];

/// `Add(stem, infl) = Head(Trim(stem) & Trim(infl), 24)`.
fn add(stem: &str, infl: &str) -> String {
    let mut s: String = String::from(stem.trim());
    s.push_str(infl.trim());
    s.chars().take(24).collect()
}

/// Port of `Support_Utils.Dictionary_Form`.
pub fn dictionary_form(de: &DictionaryEntry) -> String {
    let st = |i: usize| de.stems[i].as_str();

    // Prep special form.
    if let PartEntry::Prep(obj) = &de.part {
        return format!(
            "{}  {}  {}",
            st(0).trim(),
            de.part.pos().token(),
            obj.token()
        );
    }

    // Single-stem short-circuit (no 2nd/3rd/4th stem, not a special declension).
    let only_one_stem: bool =
        de.stems[1].is_empty() && de.stems[2].is_empty() && de.stems[3].is_empty();
    let special: bool = match &de.part {
        PartEntry::Noun(n) => n.decl.which == 9,
        PartEntry::Adj(a) => {
            a.decl.which == 9 || a.co == Comparison::Comp || a.co == Comparison::Super
        }
        PartEntry::Verb(v) => v.con == Decn::new(9, 8) || v.con == Decn::new(9, 9),
        _ => false,
    };
    if only_one_stem && !special {
        return format!("{}  {}", st(0).trim(), de.part.pos().token());
    }

    // Build the four principal parts.
    let mut ox: [String; 4] = [String::new(), String::new(), String::new(), String::new()];
    match &de.part {
        PartEntry::Noun(n) => dict_form_noun(&mut ox, de, n),
        PartEntry::Adj(a) => dict_form_adj(&mut ox, de, a),
        PartEntry::Adv(co) if *co == Comparison::X => {
            ox[0] = add(st(0), "");
            ox[1] = add(st(1), "");
            ox[2] = add(st(2), "");
        }
        PartEntry::Verb(v) => dict_form_verb(&mut ox, de, v),
        _ => {
            ox[0] = add(st(0), "");
        }
    }

    // Assemble, honouring the zzz / DEP / PERFDEF / BLANK sentinels.
    let mut form: String = String::new();
    let add_up = |form: &mut String, factor: &str| {
        let mut t: String = form.trim_end().to_string();
        t.push_str(factor.trim());
        *form = t.chars().take(100).collect();
    };
    let add_to = |form: &mut String, factor: &str| {
        let mut t: String = form.trim_end().to_string();
        t.push_str(factor);
        *form = t.chars().take(100).collect();
    };

    if ox[0].starts_with("zzz") {
        add_up(&mut form, " - ");
    } else if !ox[0].is_empty() {
        add_up(&mut form, ox[0].trim());
    }
    if ox[1].starts_with("zzz") {
        add_up(&mut form, ", - ");
    } else if !ox[1].is_empty() {
        add_up(&mut form, &format!(", {}", ox[1].trim()));
    }
    if ox[2].starts_with("zzz") {
        add_up(&mut form, ", - ");
    } else if ox[2].starts_with("DEP") || ox[2].starts_with("PERFDEF") || ox[2].starts_with("BLANK")
    {
        // sentinel, omit
    } else if !ox[2].is_empty() {
        add_up(&mut form, &format!(", {}", ox[2].trim()));
    }
    if ox[3].starts_with("zzz") {
        add_up(&mut form, ", - ");
    } else if ox[3].starts_with("BLANK") {
        // sentinel, omit
    } else if !ox[3].is_empty() {
        add_up(&mut form, &format!(", {}", ox[3].trim()));
    }

    add_to(&mut form, &format!("  {}  ", de.part.pos().token()));

    if let PartEntry::Noun(n) = &de.part {
        if (1..=5).contains(&n.decl.which) && (1..=5).contains(&n.decl.var) {
            add_to(
                &mut form,
                &format!(" ({})", FST[(n.decl.which - 1) as usize]),
            );
        }
        add_to(&mut form, &format!(" {}  ", n.gender.token()));
    }
    if let PartEntry::Verb(v) = &de.part {
        if (1..=3).contains(&v.con.which) {
            if v.con.var == 1 {
                add_to(
                    &mut form,
                    &format!(" ({})", FST[(v.con.which - 1) as usize]),
                );
            } else if v.con == Decn::new(3, 4) {
                add_to(&mut form, &format!(" ({})", FST[3]));
            }
        }
        if verb_kind_in_gen_perfdef(v.kind) {
            add_to(&mut form, &format!(" {}  ", v.kind.token()));
        }
    }

    form.trim().to_string()
}

fn verb_kind_in_gen_perfdef(k: VerbKind) -> bool {
    matches!(
        k,
        VerbKind::Gen
            | VerbKind::Dat
            | VerbKind::Abl
            | VerbKind::Trans
            | VerbKind::Intrans
            | VerbKind::Impers
            | VerbKind::Dep
            | VerbKind::Semidep
            | VerbKind::Perfdef
    )
}

fn dict_form_noun(ox: &mut [String; 4], de: &DictionaryEntry, n: &crate::records::NounEntry) {
    let st = |i: usize| de.stems[i].as_str();
    match n.decl.which {
        1 => match n.decl.var {
            1 => {
                ox[0] = add(st(0), "a");
                ox[1] = add(st(1), "ae");
            }
            6 => {
                ox[0] = add(st(0), "e");
                ox[1] = add(st(1), "es");
            }
            7 => {
                ox[0] = add(st(0), "es");
                ox[1] = add(st(1), "ae");
            }
            8 => {
                ox[0] = add(st(0), "as");
                ox[1] = add(st(1), "ae");
            }
            _ => {}
        },
        2 => match n.decl.var {
            1 => {
                ox[0] = add(st(0), "us");
                ox[1] = add(st(1), "i");
            }
            2 => {
                ox[0] = add(st(0), "um");
                ox[1] = add(st(1), "i");
            }
            3 => {
                ox[0] = add(st(0), "");
                ox[1] = add(st(1), "i");
            }
            4 => {
                ox[0] = if n.gender == crate::types::Gender::N {
                    add(st(0), "um")
                } else {
                    add(st(0), "us")
                };
                ox[1] = add(st(1), "(i)");
            }
            5 => {
                ox[0] = add(st(0), "us");
                ox[1] = add(st(1), "");
            }
            6 => {
                ox[0] = add(st(0), "os");
                ox[1] = add(st(1), "i");
            }
            7 => {
                ox[0] = add(st(0), "");
                ox[1] = add(st(1), "yos/i");
            }
            8 => {
                ox[0] = add(st(0), "on");
                ox[1] = add(st(1), "i");
            }
            9 => {
                ox[0] = add(st(0), "us");
                ox[1] = add(st(1), "i");
            }
            _ => {}
        },
        3 => {
            ox[0] = add(st(0), "");
            ox[1] = if n.decl.var == 7 || n.decl.var == 9 {
                add(st(1), "os/is")
            } else {
                add(st(1), "is")
            };
        }
        4 => match n.decl.var {
            1 => {
                ox[0] = add(st(0), "us");
                ox[1] = add(st(1), "us");
            }
            2 => {
                ox[0] = add(st(0), "u");
                ox[1] = add(st(1), "us");
            }
            3 => {
                ox[0] = add(st(0), "us");
                ox[1] = add(st(1), "u");
            }
            4 => {
                ox[0] = add(st(0), "");
                ox[1] = add(st(1), "u");
            }
            _ => {}
        },
        5 => {
            ox[0] = add(st(0), "es");
            ox[1] = add(st(1), "ei");
        }
        9 => match n.decl.var {
            8 => {
                ox[0] = add(st(0), ".");
                ox[1] = add("", "abb.");
            }
            9 => {
                ox[0] = add(st(0), "");
                ox[1] = add("", "undeclined");
            }
            _ => {}
        },
        _ => {}
    }
}

fn dict_form_adj(ox: &mut [String; 4], de: &DictionaryEntry, a: &crate::records::AdjectiveEntry) {
    let st = |i: usize| de.stems[i].as_str();
    match a.co {
        Comparison::Comp => {
            ox[0] = add(st(0), "or");
            ox[1] = add(st(0), "or");
            ox[2] = add(st(0), "us");
        }
        Comparison::Super => {
            ox[0] = add(st(0), "mus");
            ox[1] = add(st(0), "ma");
            ox[2] = add(st(0), "mum");
        }
        Comparison::Pos => match a.decl.which {
            1 => match a.decl.var {
                1 => {
                    ox[0] = add(st(0), "us");
                    ox[1] = add(st(1), "a");
                    ox[2] = add(st(1), "um");
                }
                2 => {
                    ox[0] = add(st(0), "");
                    ox[1] = add(st(1), "a");
                    ox[2] = add(st(1), "um");
                }
                3 => {
                    ox[0] = add(st(0), "us");
                    ox[1] = add(st(1), "a");
                    ox[2] = add(st(1), "um (gen -ius)");
                }
                4 => {
                    ox[0] = add(st(0), "");
                    ox[1] = add(st(1), "a");
                    ox[2] = add(st(1), "um");
                }
                5 => {
                    ox[0] = add(st(0), "us");
                    ox[1] = add(st(1), "a");
                    ox[2] = add(st(1), "ud");
                }
                _ => {}
            },
            2 => match a.decl.var {
                1 => {
                    ox[0] = add("", "-");
                    ox[1] = add(st(0), "e");
                    ox[2] = add("", "-");
                }
                2 => {
                    ox[0] = add("", "-");
                    ox[1] = add("", "a");
                    ox[2] = add("", "-");
                }
                3 => {
                    ox[0] = add(st(0), "es");
                    ox[1] = add(st(0), "es");
                    ox[2] = add(st(0), "es");
                }
                6 => {
                    ox[0] = add(st(0), "os");
                    ox[1] = add(st(0), "os");
                    ox[2] = add("", "-");
                }
                7 => {
                    ox[0] = add(st(0), "os");
                    ox[1] = add("", "-");
                    ox[2] = add("", "-");
                }
                8 => {
                    ox[0] = add("", "-");
                    ox[1] = add("", "-");
                    ox[2] = add(st(1), "on");
                }
                _ => {}
            },
            3 => match a.decl.var {
                1 => {
                    ox[0] = add(st(0), "");
                    ox[1] = add("", "(gen.)");
                    ox[2] = add(st(1), "is");
                }
                2 => {
                    ox[0] = add(st(0), "is");
                    ox[1] = add(st(1), "is");
                    ox[2] = add(st(1), "e");
                }
                3 => {
                    ox[0] = add(st(0), "");
                    ox[1] = add(st(1), "is");
                    ox[2] = add(st(1), "e");
                }
                6 => {
                    ox[0] = add(st(0), "");
                    ox[1] = add("", "(gen.)");
                    ox[2] = add(st(1), "os");
                }
                _ => {}
            },
            9 if a.decl.var == 8 => {
                ox[0] = add(st(0), ".");
                ox[1] = add("", "abb.");
            }
            9 if a.decl.var == 9 => {
                ox[0] = add(st(0), "");
                ox[1] = add("", "undeclined");
            }
            _ => {}
        },
        Comparison::X => match a.decl.which {
            1 => {
                if a.decl.var == 1 {
                    ox[0] = add(st(0), "us");
                } else {
                    ox[0] = add(st(0), "");
                }
                ox[1] = add(st(1), "a -um");
                ox[2] = add(st(2), "or -or -us");
                ox[3] = add(st(3), "mus -a -um");
            }
            3 => {
                match a.decl.var {
                    1 => {
                        ox[0] = add(st(0), "");
                        ox[1] = add(st(1), "is (gen.)");
                    }
                    2 => {
                        ox[0] = add(st(0), "is");
                        ox[1] = add(st(1), "e");
                    }
                    3 => {
                        ox[0] = add(st(0), "");
                        ox[1] = add(st(1), "is -e");
                    }
                    _ => {}
                }
                ox[2] = add(st(2), "or -or -us");
                ox[3] = add(st(3), "mus -a -um");
            }
            9 => {
                ox[0] = add(st(0), "");
                ox[1] = add("", "undeclined");
                ox[2] = add(st(2), "or -or -us");
                ox[3] = add(st(3), "mus -a -um");
            }
            _ => {}
        },
    }
}

/// The verb branch of `Dictionary_Form`: fill the four principal-part slots.
/// `DEP`, `PERFDEF` and `BLANK` are sentinels the assembly step omits.
fn dict_form_verb(ox: &mut [String; 4], de: &DictionaryEntry, v: &crate::records::VerbEntry) {
    let st = |i: usize| de.stems[i].as_str();
    if v.kind == VerbKind::Dep {
        ox[2] = String::from("DEP");
        ox[3] = add(st(3), "us sum");
        match v.con.which {
            1 => {
                ox[0] = add(st(0), "or");
                ox[1] = add(st(1), "ari");
            }
            2 => {
                ox[0] = add(st(0), "eor");
                ox[1] = add(st(1), "eri");
            }
            3 => {
                ox[0] = add(st(0), "or");
                ox[1] = if v.con.var == 4 {
                    add(st(1), "iri")
                } else {
                    add(st(1), "i")
                };
            }
            // The Ada raises Not_Found here and prints no form.
            _ => {}
        }
        return;
    }
    if v.kind == VerbKind::Perfdef {
        ox[0] = add(st(2), "i");
        ox[1] = add(st(2), "isse");
        ox[2] = add(st(3), "us");
        return;
    }
    if v.kind == VerbKind::Impers && st(0).starts_with("zzz") && st(1).starts_with("zzz") {
        // A PERFDEF impersonal.
        ox[0] = add(st(2), "it");
        ox[1] = add(st(2), "isse");
        ox[2] = add(st(3), "us est");
        return;
    }

    // OX 1
    if v.kind == VerbKind::Impers {
        match (v.con.which, v.con.var) {
            (1, _) => ox[0] = add(st(0), "at"),
            (2, _) => ox[0] = add(st(0), "et"),
            (3, 2) => ox[0] = add(st(0), "t"),
            (3, _) => {
                ox[0] = if st(0).ends_with('i') {
                    add(st(0), "t")
                } else {
                    add(st(0), "it")
                };
            }
            (5, 1) => ox[0] = add(st(0), "est"),
            (7, 1) | (7, 2) => ox[0] = add(st(0), "t"),
            _ => {}
        }
    } else if v.con.which == 2 {
        ox[0] = add(st(0), "eo");
    } else if v.con.which == 5 {
        ox[0] = add(st(0), "um");
    } else if v.con == Decn::new(7, 2) {
        ox[0] = add(st(0), "am");
    } else {
        ox[0] = add(st(0), "o");
    }

    // OX 2
    match (v.con.which, v.con.var) {
        (1, _) => ox[1] = add(st(1), "are"),
        (2, _) => ox[1] = add(st(1), "ere"),
        (3, 2) => ox[1] = add(st(1), "re"),
        // fio, fieri follows the usual conjugation except in the infinitive.
        (3, 3) if st(1).trim() == "f" => ox[1] = add(st(1), "ieri"),
        (3, 3) => ox[1] = add(st(1), "eri"),
        (3, 4) => ox[1] = add(st(1), "ire"),
        (3, _) => ox[1] = add(st(1), "ere"),
        (5, 1) => ox[1] = add(st(1), "esse"),
        (5, 2) => ox[1] = add(st(0), "e"),
        (6, 1) => ox[1] = add(st(1), "re"),
        (6, 2) => ox[1] = add(st(1), "le"),
        (7, 3) => ox[1] = add(st(1), "se"),
        (8, 1) => ox[1] = add(st(1), "are"),
        (8, 4) => ox[1] = add(st(1), "ire"),
        (8, _) => ox[1] = add(st(1), "ere"),
        (9, 8) => {
            ox[0] = add(st(0), ".");
            ox[1] = add("", "abb.");
        }
        (9, 9) => {
            ox[0] = add(st(0), "");
            ox[1] = add("", "undeclined");
        }
        _ => {}
    }

    // OX 3 & 4
    if v.kind == VerbKind::Impers {
        ox[2] = add(st(2), "it");
        ox[3] = add(st(3), "us est");
    } else if v.kind == VerbKind::Semidep {
        ox[3] = add(st(3), "us sum");
    } else if v.con == Decn::new(5, 1) {
        ox[2] = add(st(2), "i");
        ox[3] = add(st(3), "urus");
    } else if v.con.which == 8 {
        ox[2] = add("", "additional");
        ox[3] = add("", "forms");
    } else if v.con.which == 9 {
        ox[2] = String::from("BLANK");
        ox[3] = String::from("BLANK");
    } else {
        ox[2] = add(st(2), "i");
        ox[3] = add(st(3), "us");
    }

    if v.con == Decn::new(6, 1) {
        ox[2] = add(&ox[2], " (ii)");
    }
}

// ---- Grouping + the print loop ---------------------------------------------

/// A display block: the stem/inflection pairs sharing a dictionary entry, plus
/// that entry's dictionary kind and index.
struct Block {
    sra: Vec<(String, InflectionRecord)>,
    is_addon: bool,
    mnpc: usize,
}

/// Group the ordered parse array into blocks (Ada `Cycle_Over_Pa`). A block
/// is a run of one part of speech: nouns, pronouns, adjectives, numerals and
/// verb forms (V, VPAR, SUPINE) also share one dictionary entry; every other
/// part of speech (adverbs, prepositions, addons, ...) is one parse per block.
fn group(pa: &[ParseRecord]) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut i: usize = 0;
    while i < pa.len() {
        let is_addon: bool = pa[i].dict_kind == crate::types::DictionaryKind::Addons;
        let mnpc: usize = pa[i].mnpc;
        let pos: PartOfSpeech = pa[i].ir.qual.pos();
        let multi: bool = matches!(
            pos,
            PartOfSpeech::N
                | PartOfSpeech::Pron
                | PartOfSpeech::Pack
                | PartOfSpeech::Adj
                | PartOfSpeech::Num
                | PartOfSpeech::V
                | PartOfSpeech::Vpar
                | PartOfSpeech::Supine
        );
        let mut sra: Vec<(String, InflectionRecord)> = vec![(pa[i].stem.clone(), pa[i].ir.clone())];
        i += 1;
        while multi && i < pa.len() && pa[i].ir.qual.pos() == pos && pa[i].mnpc == mnpc {
            sra.push((pa[i].stem.clone(), pa[i].ir.clone()));
            i += 1;
        }
        blocks.push(Block {
            sra,
            is_addon,
            mnpc,
        });
    }
    blocks
}

/// Render a word's ordered analyses to the text `bin/words` prints (lines
/// right-trimmed; `diff -Z` makes that match the Ada output).
pub fn format_word(db: &Db, pa: &[ParseRecord]) -> String {
    let blocks: Vec<Block> = group(pa);
    let mut out: String = String::new();
    let mut osra: Option<Vec<(String, InflectionRecord)>> = None;
    let mut prev_form: Option<String> = None;

    for (bi, block) in blocks.iter().enumerate() {
        let entry: Option<&DictionaryEntry> = if block.is_addon {
            None
        } else {
            db.entries.get(block.mnpc)
        };

        // Inflection lines, unless identical to the previous block's.
        let same_as_prev: bool = osra.as_ref() == Some(&block.sra);
        if !same_as_prev {
            for (stem, ir) in &block.sra {
                let pr = ParseRecord {
                    stem: stem.clone(),
                    ir: ir.clone(),
                    dict_kind: if block.is_addon {
                        crate::types::DictionaryKind::Addons
                    } else {
                        crate::types::DictionaryKind::General
                    },
                    mnpc: block.mnpc,
                };
                out.push_str(&format_inflection(&pr, entry));
                out.push('\n');
            }
            osra = Some(block.sra.clone());
        }

        // Dictionary form, unless the same form was just printed.
        if let Some(e) = entry {
            let form: String = dictionary_form(e);
            let show: bool = bi == 0 || prev_form.as_deref() != Some(form.as_str());
            if show {
                let line: String = format_form(e);
                if !line.is_empty() {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            prev_form = Some(form);
        }

        // Meaning, printing on the last block of a run of equal meanings.
        let this_mean: String = if block.is_addon {
            db.addons
                .get(block.mnpc)
                .map(|a| a.mean.clone())
                .unwrap_or_default()
        } else {
            entry.map(|e| e.mean.clone()).unwrap_or_default()
        };
        let next_mean: Option<String> = blocks.get(bi + 1).and_then(|nb| {
            if nb.is_addon {
                None
            } else {
                db.entries.get(nb.mnpc).map(|e| e.mean.clone())
            }
        });
        let print_meaning: bool =
            block.is_addon || next_mean.as_deref() != Some(this_mean.as_str());
        if print_meaning {
            out.push_str(&format_meaning(&this_mean));
            out.push('\n');
        }
    }
    out
}
