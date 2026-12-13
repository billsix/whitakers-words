//! The Ada `List_Sweep` (`src/words_engine/words_engine-list_sweep.adb`): the
//! pass between a word's analysis and its output that orders each run of
//! regular parses, trims the ones the default `WORD.MDV` modes hide, removes
//! repeats, and relabels a few qualities for display.
//!
//! The trim follows the default modes: `Trim_Output`, `Omit_Archaic` and
//! `Omit_Uncommon` on, `Omit_Medieval` and `For_Word_List_Check` off (the
//! session does not port `#`/`!` mode changes). The capitalized-abbreviation
//! trim is not ported: it needs the word's capitalization, which the engine
//! does not receive.

use crate::engine::Db;
use crate::records::{DictionaryEntry, ParseRecord, PartEntry, Quality};
use crate::types::{
    Age, Decn, DictionaryKind, Frequency, Mood, Number, PartOfSpeech, Tense, TenseVoiceMood,
    VerbKind, Voice,
};

/// The result of a sweep: the parses to print, and whether any were trimmed
/// (the Ada `Trimmed` flag, printed as `*` after the word's output).
pub struct Swept {
    /// The parses left to print, in print order.
    pub pa: Vec<ParseRecord>,
    /// True when the trim removed at least one parse.
    pub trimmed: bool,
}

/// The dictionary entry a parse reads, for the kinds whose entries live in
/// `Db::entries` (the Ada `General .. Local`).
fn entry<'a>(db: &'a Db, pr: &ParseRecord) -> Option<&'a DictionaryEntry> {
    let in_dict: bool = matches!(
        pr.dict_kind,
        DictionaryKind::General | DictionaryKind::Special | DictionaryKind::Local
    );
    if in_dict {
        db.entries.get(pr.mnpc)
    } else {
        None
    }
}

/// Ada `D_K in Addons .. Yyy`.
fn is_addon_kind(dk: DictionaryKind) -> bool {
    matches!(
        dk,
        DictionaryKind::Addons | DictionaryKind::Xxx | DictionaryKind::Yyy
    )
}

/// Ada `Allowed_Stem` with `For_Word_List_Check` off: only verbs are checked.
fn allowed_stem(db: &Db, pr: &ParseRecord) -> bool {
    let Some(de) = entry(db, pr) else {
        return true;
    };
    let Quality::Verb(v) = &pr.ir.qual else {
        return true;
    };
    let kind: VerbKind = match &de.part {
        PartEntry::Verb(ve) => ve.kind,
        _ => VerbKind::X,
    };
    let tvm: TenseVoiceMood = v.tvm;
    let mut allowed: bool = true;

    // A bare 3 1 present imperative 2 S is allowed only for dic/duc/fac/fer.
    let bare_imperative: bool = v.con == Decn::new(3, 1)
        && tvm.tense == Tense::Pres
        && tvm.voice == Voice::Active
        && tvm.mood == Mood::Imp
        && v.person == 2
        && v.number == Number::S
        && pr.ir.ending.is_empty();
    if bare_imperative
        && !["dic", "duc", "fac", "fer"]
            .iter()
            .any(|end: &&str| pr.stem.trim().ends_with(end))
    {
        allowed = false;
    }

    let imperative_ok: bool = (tvm.tense == Tense::Pres && v.person == 2)
        || (tvm.tense == Tense::Fut && (v.person == 2 || v.person == 3));
    if tvm.mood == Mood::Imp && !imperative_ok {
        allowed = false;
    }

    if kind == VerbKind::Impers && v.person != 3 {
        allowed = false;
    }

    if kind == VerbKind::Dep {
        if tvm.voice == Voice::Active && tvm.mood == Mood::Inf && tvm.tense == Tense::Fut {
            allowed = true;
        } else if tvm.voice == Voice::Active
            && matches!(tvm.mood, Mood::Ind | Mood::Sub | Mood::Imp | Mood::Inf)
        {
            allowed = false;
        }
    }

    let semidep_wrong_voice: bool = (tvm.voice == Voice::Passive
        && matches!(tvm.tense, Tense::Pres | Tense::Impf | Tense::Fut))
        || (tvm.voice == Voice::Active
            && matches!(tvm.tense, Tense::Perf | Tense::Plup | Tense::Futp));
    if kind == VerbKind::Semidep
        && matches!(tvm.mood, Mood::Ind | Mood::Sub | Mood::Imp)
        && semidep_wrong_voice
    {
        allowed = false;
    }
    allowed
}

/// Ada `Order_Parse_Array`: bubble-sort one run of regular parses with
/// `compare`, then trim it. Returns the kept parses; sets `trimmed` when any
/// were dropped.
fn order_parse_array(db: &Db, run: &[ParseRecord], trimmed: &mut bool) -> Vec<ParseRecord> {
    /// The local `"<"`: first-declension pronouns compare by their variant
    /// (set to the pronoun kind by the sweep), the rest by the inflection order.
    fn local_less(left: &Quality, right: &Quality) -> bool {
        match (left, right) {
            (Quality::Pron(l), Quality::Pron(r)) if l.decl.which == 1 => l.decl.var < r.decl.var,
            _ => crate::engine::qual_less(left, right),
        }
    }

    /// The local `Equ`, the equality matching `local_less`.
    fn local_equ(left: &Quality, right: &Quality) -> bool {
        match (left, right) {
            (Quality::Pron(l), Quality::Pron(r)) if l.decl.which == 1 => l.decl.var == r.decl.var,
            _ => left == right,
        }
    }

    /// Ada `Compare`: true when `r` must move before `l`. Its meaning test is
    /// left out: it is reached only for parses of the same entry, whose
    /// meanings are equal.
    fn compare(l: &ParseRecord, r: &ParseRecord) -> bool {
        let same_entry: bool = r.dict_kind == l.dict_kind && r.mnpc == l.mnpc;
        r.dict_kind.ord() > l.dict_kind.ord()
            || (r.dict_kind == l.dict_kind && r.mnpc < l.mnpc)
            || (same_entry && local_less(&r.ir.qual, &l.ir.qual))
            || (same_entry
                && local_equ(&r.ir.qual, &l.ir.qual)
                && r.ir.ending.len() < l.ir.ending.len())
            || (same_entry
                && local_equ(&r.ir.qual, &l.ir.qual)
                && r.ir.ending.len() == l.ir.ending.len()
                && crate::engine::qual_less(&r.ir.qual, &l.ir.qual))
    }

    let mut sl: Vec<ParseRecord> = run.to_vec();
    if sl.is_empty() {
        return sl;
    }
    loop {
        let mut hits: usize = 0;
        for i in 0..sl.len() - 1 {
            if compare(&sl[i], &sl[i + 1]) {
                sl.swap(i, i + 1);
                hits += 1;
            }
        }
        if hits == 0 {
            break;
        }
    }

    // Whether the run has a reading that is not archaic, and one that is not
    // uncommon, judging both the inflection and the dictionary entry.
    let readings: Vec<(&ParseRecord, &DictionaryEntry)> = sl
        .iter()
        .filter_map(|pr: &ParseRecord| Some((pr, entry(db, pr)?)))
        .collect();
    let not_only_archaic: bool =
        readings
            .iter()
            .any(|(pr, de): &(&ParseRecord, &DictionaryEntry)| {
                (pr.ir.age == Age::X || pr.ir.age.ord() > Age::A.ord())
                    && (de.tran.age == Age::X || de.tran.age.ord() > Age::A.ord())
            });
    let not_only_uncommon: bool =
        readings
            .iter()
            .any(|(pr, de): &(&ParseRecord, &DictionaryEntry)| {
                (pr.ir.freq == Frequency::X || pr.ir.freq.ord() < Frequency::C.ord())
                    && (de.tran.freq == Frequency::X || de.tran.freq.ord() < Frequency::D.ord())
            });

    let mut kept: Vec<ParseRecord> = Vec::with_capacity(sl.len());
    for pr in sl {
        let drop: bool = !allowed_stem(db, &pr)
            || (not_only_archaic && pr.ir.age == Age::A)
            || (not_only_uncommon && pr.ir.freq.ord() >= Frequency::C.ord());
        if drop {
            *trimmed = true;
        } else {
            kept.push(pr);
        }
    }
    kept
}

/// Ada `List_Sweep` over one word's parses: order each run of regular parses,
/// drop the ones the Ada trims (archaic or uncommon beside a better reading,
/// forms a verb does not have), then compress duplicates.
///
/// ```
/// use words_core::records::ParseRecord;
/// use words_core::sweep::{list_sweep, Swept};
/// # use words_core::engine::{self, Db};
/// # let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
/// let parses: Vec<ParseRecord> = db.analyze("gentis");
/// let found: usize = parses.len();
/// let swept: Swept = list_sweep(&db, parses);
/// // An archaic inflection is trimmed beside the classical ones.
/// assert!(swept.trimmed);
/// assert!(swept.pa.len() < found);
///
/// let none: Swept = list_sweep(&db, Vec::new());
/// assert!(none.pa.is_empty() && !none.trimmed);
/// ```
#[must_use]
pub fn list_sweep(db: &Db, mut pa: Vec<ParseRecord>) -> Swept {
    /// Ada `Pronoun_Kind_Type'Pos` of a first-declension general pronoun's
    /// entry, or `None` for any other parse.
    fn pronoun_kind(db: &Db, pr: &ParseRecord) -> Option<u8> {
        if pr.dict_kind != DictionaryKind::General {
            return None;
        }
        match &db.entries.get(pr.mnpc)?.part {
            PartEntry::Pron(p) if p.decl.which == 1 => Some(p.kind.ord()),
            _ => None,
        }
    }

    /// Ada `Addons .. Yyy` or a tackon/prefix/suffix quality: a fix or trick line.
    fn is_fix(pr: &ParseRecord) -> bool {
        is_addon_kind(pr.dict_kind)
            || matches!(
                pr.ir.qual.pos(),
                PartOfSpeech::Tackon | PartOfSpeech::Prefix | PartOfSpeech::Suffix
            )
    }

    let mut trimmed: bool = false;
    if pa.is_empty() {
        return Swept { pa, trimmed };
    }

    // Reset_Pronoun_Kind: order first-declension pronouns by their kind.
    for pr in &mut pa {
        if let Some(kind) = pronoun_kind(db, pr) {
            if let Quality::Pron(m) = &mut pr.ir.qual {
                m.decl.var = kind;
            }
        }
    }

    // Sweeping: walk backwards; each run of regular parses is ordered and
    // trimmed when the fix before it (or the start of the array) is reached.
    // Indices are 0-based; `run_end` is the exclusive end of the current run.
    let mut fix_on: bool = false;
    let mut pw_on: bool = false;
    let mut run_end: Option<usize> = None;
    for j in (0..pa.len()).rev() {
        let fix: bool = is_fix(&pa[j]);
        if fix && pw_on {
            fix_on = true;
            pw_on = false;
            let end: usize = run_end.take().unwrap_or(j + 1);
            let kept: Vec<ParseRecord> = order_parse_array(db, &pa[j + 1..end], &mut trimmed);
            pa.splice(j + 1..end, kept);
        } else if (fix && fix_on)
            || ((is_addon_kind(pa[j].dict_kind) || pa[j].ir.qual.pos() == PartOfSpeech::X)
                && !pw_on)
        {
            // Another fix in the same group, or a trailing fix with no parse
            // after it (the Ada's shift there is a no-op: nothing has been
            // trimmed yet).
        } else {
            pw_on = true;
            fix_on = false;
            if run_end.is_none() {
                run_end = Some(j + 1);
            }
            if j == 0 {
                let end: usize = run_end.take().unwrap_or(1);
                let kept: Vec<ParseRecord> = order_parse_array(db, &pa[..end], &mut trimmed);
                pa.splice(..end, kept);
            }
        }
    }

    // Compress_Loop: drop a parse with the quality and entry of the one before
    // it (fix and trick kinds excepted), or one equal to the parse after it.
    // `opr` and `pr` are copies because `pa.remove` moves the elements.
    if !pa.is_empty() {
        let mut opr: ParseRecord = pa[0].clone();
        let mut j: usize = 1;
        while j < pa.len() {
            let pr: ParseRecord = pa[j].clone();
            if pr != opr {
                let skip_kind: bool = matches!(
                    pr.dict_kind,
                    DictionaryKind::Xxx | DictionaryKind::Yyy | DictionaryKind::Ppp
                );
                if skip_kind {
                    j += 1;
                } else if (pr.ir.qual == opr.ir.qual && pr.mnpc == opr.mnpc)
                    || (j + 1 < pa.len() && pa[j] == pa[j + 1])
                {
                    pa.remove(j);
                }
            } else {
                j += 1;
            }
            opr = pr;
        }
    }

    // Display relabeling: pronoun variants back to 0, conjugation 3 4 as 4 1.
    for pr in &mut pa {
        match &mut pr.ir.qual {
            Quality::Pron(m) if m.decl.which == 1 => m.decl.var = 0,
            Quality::Verb(v) if v.con == Decn::new(3, 4) => v.con = Decn::new(4, 1),
            _ => {}
        }
    }
    Swept { pa, trimmed }
}
