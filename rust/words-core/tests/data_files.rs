//! Integration tests that parse the real shipped data files at the repository
//! root (two directories up from this crate). These double as a coarse parity
//! check against the counts the Ada program reports in its startup banner.

use std::path::PathBuf;

/// The repository root, resolved at runtime by walking up from the cwd for
/// `INFLECTS.LAT` (so the tests work whether built on the host or run in the
/// container, where the mount path differs from the baked CARGO_MANIFEST_DIR).
fn repo_root() -> PathBuf {
    if let Ok(mut dir) = std::env::current_dir() {
        loop {
            if dir.join("INFLECTS.LAT").is_file() {
                return dir;
            }
            if !dir.pop() {
                break;
            }
        }
    }
    let mut path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    path
}

/// Path to a data file at the repository root.
fn repo_file(name: &str) -> PathBuf {
    repo_root().join(name)
}

#[test]
fn parses_every_inflects_line() {
    let path: PathBuf = repo_file("INFLECTS.LAT");
    let text: String = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    let records = words_core::data::inflects::parse(&text).expect("parse INFLECTS.LAT");
    // The Ada banner reports 1797 inflection entries loaded.
    assert_eq!(records.len(), 1797, "inflection count");
}

#[test]
fn parses_every_dictline_entry() {
    let path: PathBuf = repo_file("DICTLINE.GEN");
    let text: String = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    let entries = words_core::data::dict::parse(&text).expect("parse DICTLINE.GEN");
    // DICTLINE.GEN has one entry per line, no blanks.
    assert_eq!(entries.len(), 39335, "dictionary entry count");
}

#[test]
fn parses_addons() {
    use words_core::data::addons::AddonKind;
    let path: PathBuf = repo_file("ADDONS.LAT");
    let text: String = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    let addons = words_core::data::addons::parse(&text).expect("parse ADDONS.LAT");
    // Banner: 6+129 prefixes, 179 suffixes, 18+11 tackons = 135 / 179 / 29.
    let count = |k: AddonKind| addons.iter().filter(|a| a.kind == k).count();
    assert_eq!(count(AddonKind::Prefix), 135, "prefix count");
    assert_eq!(count(AddonKind::Suffix), 179, "suffix count");
    assert_eq!(count(AddonKind::Tackon), 29, "tackon count");
}

#[test]
fn parses_uniques() {
    let path: PathBuf = repo_file("UNIQUES.LAT");
    let text: String = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    let uniques = words_core::data::uniques::parse(&text).expect("parse UNIQUES.LAT");
    // The Ada banner reports 79 uniques.
    assert_eq!(uniques.len(), 79, "unique count");
}
