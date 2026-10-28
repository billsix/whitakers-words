//! Thin text CLI driver over `words-core`, mirroring the Ada `words` I/O loop
//! closely enough to reuse the `test/` fixtures as a differential oracle.
//!
//! It reads words from stdin (whitespace-separated, surrounding punctuation
//! stripped) and prints each word's analysis. Unlike the Ada program it prints no
//! banner or `=>` prompt, so its output lines up with the fixtures after the
//! harness's `ignore-top-and-tail` filter.
//!
//! The data directory is taken from `WHITAKERS_WORDS_DATADIR`, else the current
//! directory, else the first ancestor that contains `INFLECTS.LAT`.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use words_core::engine::Db;
use words_core::format::format_word;

fn find_datadir() -> PathBuf {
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

/// Strip surrounding non-alphabetic characters from a raw token.
fn clean(token: &str) -> &str {
    token.trim_matches(|c: char| !c.is_ascii_alphabetic())
}

fn main() {
    let datadir: PathBuf = find_datadir();
    let db: Db = match Db::load_from_dir(Path::new(&datadir)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("words: cannot load data from {}: {e}", datadir.display());
            std::process::exit(1);
        }
    };

    let mut input: String = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("words: error reading stdin");
        std::process::exit(1);
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();
    for raw in input.split_whitespace() {
        let word: &str = clean(raw);
        if word.is_empty() {
            continue;
        }
        let pa = db.analyze(word);
        let _ = out.write_all(format_word(&db, &pa).as_bytes());
        let _ = out.write_all(b"\n");
    }
    // The Ada output (after the harness trim) ends with one extra blank line.
    let _ = out.write_all(b"\n");
}
