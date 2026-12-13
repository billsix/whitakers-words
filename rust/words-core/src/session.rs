//! The interactive `words` program: the banner, the `=>` prompt loop, the
//! blank-line exit, the `~E`/`~L` language switch, and the splitting of an input
//! line into words (Ada `Process_Input`, `Parse.Analyse_Line`).
//!
//! The text matches the Ada `bin/words` transcript (stdin not a file, the shipped
//! `WORD.MDV` in effect), so the CLI's whole output can be compared with the
//! Ada's (`diff -Z --strip-trailing-cr`). Two things differ: meaning lines carry
//! no CR (the Ada prints the CR from `DICTLINE.GEN`), and the banner counts are
//! the Rust port's own (the test harness deletes the banner).
//!
//! Not ported: the `#` parameter and `!` developer-mode dialogs, `@file` input,
//! output to a file, and compounds with `sum`/`esse` (the Ada `Used_Next_Word`).
//! Such lines are parsed as Latin.

use crate::data::addons::{AddonEntry, AddonKind};
use crate::engine::Db;
use crate::format;
use crate::sweep::{self, Swept};
use crate::types::PartOfSpeech;

/// Which way the program translates (Ada `Language_Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// Latin words in, English meanings out (the default).
    LatinToEnglish,
    /// An English word in, Latin dictionary entries out (`~E`).
    EnglishToLatin,
}

impl Language {
    /// The Ada `Language_Type'Image`.
    fn image(self) -> &'static str {
        match self {
            Language::LatinToEnglish => "LATIN_TO_ENGLISH",
            Language::EnglishToLatin => "ENGLISH_TO_LATIN",
        }
    }
}

/// The prompt printed before each input line.
const PROMPT: &str = "\n=>";

/// One run of the interactive program over a stream of input lines.
pub struct Session<'a> {
    db: &'a Db,
    language: Language,
    after_blank: bool,
    finished: bool,
}

/// Split an input line into words as the Ada does: cut at the first `--`
/// (`String_Before_Dash`, which keeps the first dash), turn everything except
/// letters, spaces and `.` into a space and follow each `.` with a space
/// (`Strip_Non_Alpha_Etc`), then split at spaces, dropping empty words and lone
/// periods (`Make_Words`).
///
/// ```
/// use words_core::session::make_words;
/// assert_eq!(make_words("rem acu tetigisti -- a proverb"), ["rem", "acu", "tetigisti"]);
/// assert_eq!(make_words("Arma, virumque. cano"), ["Arma", "virumque.", "cano"]);
/// ```
pub fn make_words(line: &str) -> Vec<String> {
    let undashed: &str = match line.find("--") {
        Some(idx) if idx > 0 => &line[..=idx],
        _ => line,
    };
    let mut stripped: String = String::with_capacity(undashed.len() * 2);
    for c in undashed.chars() {
        if c.is_ascii_alphabetic() || c == ' ' || c == '.' {
            stripped.push(c);
            if c == '.' {
                stripped.push(' ');
            }
        } else {
            stripped.push(' ');
        }
    }
    stripped
        .split(' ')
        .filter(|w: &&str| !w.is_empty() && *w != ".")
        .map(str::to_string)
        .collect()
}

/// A word as the analysis sees it: a trailing period dropped, and `qv`
/// read as `qu` (the Ada `Do_Qvae_Kludge`).
///
/// ```
/// use words_core::session::input_word;
/// assert_eq!(input_word("qvae."), "quae");
/// assert_eq!(input_word("QVAE"), "QUAE");
/// ```
#[must_use]
pub fn input_word(word: &str) -> String {
    let mut bytes: Vec<u8> = word.strip_suffix('.').unwrap_or(word).as_bytes().to_vec();
    for i in 0..bytes.len().saturating_sub(1) {
        match (bytes[i], bytes[i + 1]) {
            (b'Q', b'V') => bytes[i + 1] = b'U',
            (b'q', b'v') => bytes[i + 1] = b'u',
            _ => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// One word's output as the Ada `List_Stems` prints it, less its final
/// newline: the swept analyses (or the `UNKNOWN` line when none are left),
/// then `*` when the sweep trimmed any.
///
/// ```
/// use words_core::session::render_word;
/// # use words_core::engine::{self, Db};
/// # let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
/// assert_eq!(
///     render_word(&db, "zzzq").trim_end(),
///     "zzzq                             ========   UNKNOWN"
/// );
/// assert!(render_word(&db, "gentis").ends_with("\n*"));
/// ```
pub fn render_word(db: &Db, word: &str) -> String {
    let swept: Swept = sweep::list_sweep(db, db.analyze(word));
    let mut out: String = if swept.pa.is_empty() {
        unknown_line(word)
    } else {
        format::format_word(db, &swept.pa)
    };
    if swept.trimmed {
        out.push('*');
    }
    out
}

/// Ada `List_Unknowns` on the screen: the word, `Set_Col (30)`, the marker.
/// `Set_Col` to a column already passed starts a new line first.
fn unknown_line(word: &str) -> String {
    let mut out: String = word.to_string();
    let width: usize = word.chars().count();
    if width > 29 {
        out.push('\n');
        out.push_str(&" ".repeat(29));
    } else {
        out.push_str(&" ".repeat(29 - width));
    }
    out.push_str("    ========   UNKNOWN    \n");
    out
}

/// The analyses of every word of a Latin line, each followed by a blank line,
/// as the Ada prints them for one line (also its whole output for words given
/// on the command line).
///
/// ```
/// use words_core::session::{parse_latin_line, render_word};
/// # use words_core::engine::{self, Db};
/// # let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
/// assert_eq!(
///     parse_latin_line(&db, "amat, zzzq. -- a comment"),
///     format!("{}\n{}\n", render_word(&db, "amat"), render_word(&db, "zzzq"))
/// );
/// ```
pub fn parse_latin_line(db: &Db, line: &str) -> String {
    let mut out: String = String::new();
    for word in make_words(line) {
        out.push_str(&render_word(db, &input_word(&word)));
        out.push('\n');
    }
    out
}

/// An English line: look up its first word, restricted to the part of speech
/// that follows it, if any (Ada `Parse_English_Word`, which reads the part of
/// speech from the trimmed line starting just past the word's own length).
///
/// ```no_run
/// # use words_core::engine::{find_datadir, Db};
/// # let db: Db = Db::load_from_dir(&find_datadir()).expect("the data files");
/// let text: String = words_core::session::parse_english_line(&db, "grain N");
/// ```
pub fn parse_english_line(db: &Db, line: &str) -> String {
    let Some(first) = make_words(line).into_iter().next() else {
        return String::new();
    };
    let word: String = input_word(&first);
    let pofs: PartOfSpeech = line
        .trim_matches(' ')
        .get(word.len()..)
        .unwrap_or("")
        .trim_start_matches(' ')
        .chars()
        .take_while(|c: &char| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>()
        .to_ascii_uppercase()
        .parse()
        .unwrap_or(PartOfSpeech::X);
    db.search_english(&word, pofs)
}

impl<'a> Session<'a> {
    /// A new session, translating Latin to English. Feed it lines; two blank
    /// lines in a row end it.
    ///
    /// ```
    /// use words_core::session::{Language, Session};
    /// # use words_core::engine::{self, Db};
    /// # let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
    /// let mut session: Session<'_> = Session::new(&db);
    /// assert!(session.start().ends_with("\n=>"));
    /// assert_eq!(session.language(), Language::LatinToEnglish);
    ///
    /// assert_eq!(
    ///     session.feed_line("~E"),
    ///     "Language changed to ENGLISH_TO_LATIN\n\
    ///      Input a single English word (+ part of speech - N, ADJ, V, PREP, . .. )\n\n=>"
    /// );
    /// assert_eq!(session.language(), Language::EnglishToLatin);
    ///
    /// assert_eq!(session.feed_line(""), "Blank exits =>");
    /// assert!(!session.is_finished());
    /// assert_eq!(session.feed_line(""), "\n");
    /// assert!(session.is_finished());
    /// assert_eq!(session.feed_line("amat"), "");
    /// ```
    pub fn new(db: &'a Db) -> Self {
        Session {
            db,
            language: Language::LatinToEnglish,
            after_blank: false,
            finished: false,
        }
    }

    /// The current translation direction (example on [`Session::new`]).
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// Whether the session has ended (two blank lines in a row; example on
    /// [`Session::new`]).
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// The text printed before the first line is read: the banner and the
    /// first prompt (example on [`Session::new`]).
    #[must_use]
    pub fn start(&self) -> String {
        let db: &Db = self.db;
        let count = |kind: AddonKind| -> usize {
            db.addons
                .iter()
                .filter(|a: &&AddonEntry| a.kind == kind)
                .count()
        };
        let packons: usize = db
            .addons
            .iter()
            .filter(|a: &&AddonEntry| {
                let toks: Vec<&str> = a.entry_line.split_whitespace().collect();
                a.kind == AddonKind::Tackon
                    && toks.first() == Some(&"PACK")
                    && matches!(toks.get(1), Some(&"1") | Some(&"2"))
                    && a.mean.starts_with("PACKON w/")
            })
            .count();
        let tickons: usize = db
            .addons
            .iter()
            .filter(|a: &&AddonEntry| {
                a.kind == AddonKind::Prefix
                    && a.entry_line.split_whitespace().next() == Some("PACK")
            })
            .count();
        let addons: String = format!(
            "ADDONS loading {}+{:>2} TACKONS {}+{:>3} PREFIXES {:>3} SUFFIXES ",
            count(AddonKind::Tackon) - packons,
            packons,
            tickons,
            count(AddonKind::Prefix) - tickons,
            count(AddonKind::Suffix),
        );
        let loaded = |label: &str, n: usize, what: &str| -> String {
            format!(
                "{:<54}--  Loaded correctly\n",
                format!("{label:<32}--  {n:>6} {what}")
            )
        };
        [
            "MDEV_FILE found - Using those MDEVs and parameters\n".to_string(),
            loaded(
                "INFLECTION_ARRAY being loaded",
                db.inflections.len(),
                "entries",
            ),
            loaded("GENERAL Dictionary loading", db.stem_count(), "stems"),
            loaded("UNIQUES file loading", db.uniques_count, "entries"),
            format!("{addons:<59}--  Loaded correctly\n"),
            "Copyright (c) 1993-2006 - Free for any use - Version 1.99.0\n".to_string(),
            "For updates and latest version check http://www.erols.com/whitaker/words.htm\n"
                .to_string(),
            "Comments? William Whitaker, Box 51225  Midland  TX  79710  USA - whitaker@erols.com\n"
                .to_string(),
            "\n".to_string(),
            "Input a word or line of Latin and ENTER to get the forms and meanings\n".to_string(),
            "    Or Input @ and the name of a file containing words or lines\n".to_string(),
            "    Or Input # to change parameters and mode of the program\n".to_string(),
            "    Or Input ? to get help wherever available on individual parameters\n".to_string(),
            "Two empty lines (just a RETURN/ENTER) from the keyboard exits the program\n"
                .to_string(),
            "English-to-Latin available\n".to_string(),
            "~E changes to English-to-Latin, ~L changes back     [tilde E]\n".to_string(),
            PROMPT.to_string(),
        ]
        .concat()
    }

    /// Handle one input line (without its `\n`) and return what the program
    /// prints in response, up to and including the next prompt. After the
    /// session has finished this returns an empty string (example on
    /// [`Session::new`]).
    pub fn feed_line(&mut self, line: &str) -> String {
        if self.finished {
            return String::new();
        }
        // Empty or all spaces (Ada `Trim (Line) = ""`, spaces only).
        if line.bytes().all(|c: u8| c == b' ') {
            if self.after_blank {
                self.finished = true;
                return "\n".to_string();
            }
            self.after_blank = true;
            return "Blank exits =>".to_string();
        }
        self.after_blank = false;
        let mut out: String = self.process(line);
        out.push_str(PROMPT);
        out
    }

    /// What the program prints when input ends before two blank lines.
    ///
    /// ```
    /// use words_core::session::Session;
    /// # use words_core::engine::{self, Db};
    /// # let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
    /// let mut session: Session<'_> = Session::new(&db);
    /// assert!(session.finish().starts_with("Raised END_ERROR"));
    /// assert_eq!(session.finish(), "");
    /// ```
    pub fn finish(&mut self) -> String {
        if self.finished {
            return String::new();
        }
        self.finished = true;
        "Raised END_ERROR, although in STANDARD_INPUT\n\
         ^Z is inappropriate keyboard Input, WORDS should be terminated with a blank line\n\
         Giving up!\n"
            .to_string()
    }

    /// A non-blank line: a `~` language switch, or words to look up.
    fn process(&mut self, line: &str) -> String {
        if let Some(rest) = line.strip_prefix('~') {
            return self.change_language(rest.chars().next().unwrap_or(' '));
        }
        match self.language {
            Language::EnglishToLatin => parse_english_line(self.db, line),
            Language::LatinToEnglish => {
                let words: String = parse_latin_line(self.db, line);
                if words.is_empty() {
                    words
                } else {
                    format!("\n{words}")
                }
            }
        }
    }

    /// Ada `Change_Language`.
    fn change_language(&mut self, c: char) -> String {
        match c.to_ascii_uppercase() {
            'L' => {
                self.language = Language::LatinToEnglish;
                format!("Language changed to {}\n", self.language.image())
            }
            'E' => {
                self.language = Language::EnglishToLatin;
                format!(
                    "Language changed to {}\n\
                     Input a single English word (+ part of speech - N, ADJ, V, PREP, . .. )\n",
                    self.language.image()
                )
            }
            _ => format!(
                "Bad LANGUAGE Input - no change, remains {}\n",
                self.language.image()
            ),
        }
    }
}

/// Run a whole session over `input` (lines separated by `\n`) and return the
/// complete transcript, as `bin/words < input` prints it.
///
/// ```
/// use words_core::session::{self, Session};
/// # use words_core::engine::{self, Db};
/// # let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
/// let transcript: String = session::run(&db, "amat\n\n\n");
/// assert!(transcript.starts_with(&Session::new(&db).start()));
/// assert!(transcript.ends_with("=>Blank exits =>\n"));
/// ```
pub fn run(db: &Db, input: &str) -> String {
    let mut session: Session<'_> = Session::new(db);
    let mut out: String = session.start();
    for line in input.split_terminator('\n') {
        out.push_str(&session.feed_line(line));
        if session.is_finished() {
            return out;
        }
    }
    out.push_str(&session.finish());
    out
}
