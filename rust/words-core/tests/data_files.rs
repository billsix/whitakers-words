//! Integration tests that parse the real shipped data files at the repository
//! root. These double as a coarse parity check against the counts the Ada
//! program reports in its startup banner.

use words_core::data::addons::{self, AddonEntry, AddonKind};
use words_core::data::{dict, inflects, uniques};
use words_core::engine;

/// The text of a data file at the repository root.
fn read_data_file(name: &str) -> String {
    std::fs::read_to_string(engine::find_datadir().join(name))
        .unwrap_or_else(|e| panic!("reading {name}: {e}"))
}

#[test]
fn parses_every_inflects_line() {
    // The Ada banner reports 1797 inflection entries loaded.
    assert_eq!(
        inflects::parse(&read_data_file("INFLECTS.LAT"))
            .expect("parse INFLECTS.LAT")
            .len(),
        1797,
        "inflection count"
    );
}

#[test]
fn parses_every_dictline_entry() {
    // DICTLINE.GEN has one entry per line, no blanks.
    assert_eq!(
        dict::parse(&read_data_file("DICTLINE.GEN"))
            .expect("parse DICTLINE.GEN")
            .len(),
        39335,
        "dictionary entry count"
    );
}

#[test]
fn parses_addons() {
    let addons: Vec<AddonEntry> =
        addons::parse(&read_data_file("ADDONS.LAT")).expect("parse ADDONS.LAT");
    let count =
        |k: AddonKind| -> usize { addons.iter().filter(|a: &&AddonEntry| a.kind == k).count() };
    // Banner: 6+129 prefixes, 179 suffixes, 18+11 tackons = 135 / 179 / 29.
    assert_eq!(count(AddonKind::Prefix), 135, "prefix count");
    assert_eq!(count(AddonKind::Suffix), 179, "suffix count");
    assert_eq!(count(AddonKind::Tackon), 29, "tackon count");
}

#[test]
fn parses_uniques() {
    // The Ada banner reports 79 uniques.
    assert_eq!(
        uniques::parse(&read_data_file("UNIQUES.LAT"))
            .expect("parse UNIQUES.LAT")
            .len(),
        79,
        "unique count"
    );
}
