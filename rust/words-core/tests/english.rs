//! The English index against the Ada build's `EWDSLIST.GEN`.
//!
//! The Ada `makeewds` writes `EWDSLIST.GEN` and `sort` orders it; the Rust port
//! builds the same lines from `DICTLINE.GEN`. `EWDSLIST.GEN` is generated (and
//! gitignored), so this test checks it only where the Ada data has been built
//! (`make ada-build`); without it, the test says so and passes.

use std::path::PathBuf;

use words_core::data::dict;
use words_core::engine;
use words_core::english::{self, EwdsRecord};
use words_core::records::DictionaryEntry;

#[test]
fn english_word_list_matches_ada_ewdslist() {
    let root: PathBuf = engine::find_datadir();
    let oracle_path: PathBuf = root.join("EWDSLIST.GEN");
    let Ok(oracle) = std::fs::read_to_string(&oracle_path) else {
        eprintln!(
            "skipped: {} not built (run make ada-build)",
            oracle_path.display()
        );
        return;
    };
    let dictline: String =
        std::fs::read_to_string(root.join("DICTLINE.GEN")).expect("read DICTLINE.GEN");
    let (entries, means): (Vec<DictionaryEntry>, Vec<String>) =
        dict::parse_with_ada_meanings(&dictline).expect("parse DICTLINE.GEN");
    let mut lines: Vec<String> = english::extract_records(&entries, &means)
        .iter()
        .map(EwdsRecord::line)
        .collect();
    lines.sort_by(|a: &String, b: &String| a.as_bytes().cmp(b.as_bytes()));
    let expected: Vec<&str> = oracle.lines().collect();
    if let Some(i) = lines
        .iter()
        .zip(&expected)
        .position(|(got, want): (&String, &&str)| got != want)
    {
        panic!(
            "line {}: got\n{:?}\nwant\n{:?}",
            i + 1,
            lines[i],
            expected[i]
        );
    }
    assert_eq!(lines.len(), expected.len(), "line count differs");
}
