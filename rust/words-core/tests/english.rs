//! The English index against the Ada build's `EWDSLIST.GEN`.
//!
//! The Ada `makeewds` writes `EWDSLIST.GEN` and `sort` orders it; the Rust port
//! builds the same lines from `DICTLINE.GEN`. `EWDSLIST.GEN` is generated (and
//! gitignored), so this test checks it only where the Ada data has been built
//! (`make ada-build`); without it, the test says so and passes.

use std::path::PathBuf;

use words_core::data::dict::parse_with_ada_meanings;
use words_core::english::{extract_records, EwdsRecord};

fn repo_root() -> Option<PathBuf> {
    let mut dir: PathBuf = std::env::current_dir().ok()?;
    loop {
        if dir.join("INFLECTS.LAT").is_file() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

#[test]
fn english_word_list_matches_ada_ewdslist() {
    let root: PathBuf = repo_root().expect("no INFLECTS.LAT above the cwd");
    let oracle_path: PathBuf = root.join("EWDSLIST.GEN");
    let Ok(oracle) = std::fs::read_to_string(&oracle_path) else {
        eprintln!(
            "skipped: {} not built (run make ada-build)",
            oracle_path.display()
        );
        return;
    };
    let dictline: String = std::fs::read_to_string(root.join("DICTLINE.GEN")).unwrap();
    let (entries, means) = parse_with_ada_meanings(&dictline).unwrap();
    let mut lines: Vec<String> = extract_records(&entries, &means)
        .iter()
        .map(EwdsRecord::line)
        .collect();
    lines.sort_by(|a: &String, b: &String| a.as_bytes().cmp(b.as_bytes()));
    let expected: Vec<&str> = oracle.lines().collect();
    let first_difference: Option<usize> = lines
        .iter()
        .zip(&expected)
        .position(|(got, want): (&String, &&str)| got != want);
    if let Some(i) = first_difference {
        panic!(
            "line {}: got\n{:?}\nwant\n{:?}",
            i + 1,
            lines[i],
            expected[i]
        );
    }
    assert_eq!(lines.len(), expected.len(), "line count differs");
}
