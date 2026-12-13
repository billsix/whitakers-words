//! End-to-end byte-parity tests against the Ada `bin/words` fixtures in `test/`.
//!
//! Each fixture's `expected.txt` is the reference output (already stripped of the
//! banner/prompt). We run the engine + formatter over the fixture input and
//! compare the way the fixture harness does — `diff -Z --strip-trailing-cr`,
//! i.e. line by line with trailing whitespace (and any `\r`) removed.
//!
//! The whole interactive transcript is produced ([`session::run`]) and trimmed
//! as the harness trims the Ada's. Only the fixtures the current engine covers
//! are asserted; `10_aeneid` does not pass yet.

use words_core::engine::{self, Db};
use words_core::session;

/// The program's transcript for a fixture input, trimmed the way
/// `test/ignore-top-and-tail` trims the Ada's (`sed '1,18 d; $ d'`: the
/// banner, the first prompt line and the last line go).
fn run(db: &Db, input: &str) -> String {
    let transcript: String = session::run(db, input);
    let lines: Vec<&str> = transcript.lines().collect();
    let kept: &[&str] = if lines.len() > 19 {
        &lines[18..lines.len() - 1]
    } else {
        &[]
    };
    kept.iter().map(|l: &&str| format!("{l}\n")).collect()
}

/// Normalize like `diff -Z --strip-trailing-cr`: trailing whitespace off each
/// line, and ignore trailing blank lines.
fn normalize(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .map(|l: &str| l.trim_end().to_string())
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Assert that the Rust transcript for a `test/` fixture matches its
/// `expected.txt` as the harness compares them.
fn assert_fixture(name: &str) {
    let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("load the data");
    let read = |file: &str| -> String {
        std::fs::read_to_string(engine::find_datadir().join("test").join(name).join(file))
            .unwrap_or_else(|e| panic!("reading {name}/{file}: {e}"))
    };
    assert_eq!(
        normalize(&run(&db, &read("input.txt"))),
        normalize(&read("expected.txt")),
        "fixture {name} did not match the Ada oracle"
    );
}

#[test]
fn fixture_05_multusque_is_byte_identical() {
    assert_fixture("05_multusque");
}

#[test]
fn fixture_20_ius_is_byte_identical() {
    assert_fixture("20_ius");
}

#[test]
fn fixture_30_qualdupes_is_byte_identical() {
    assert_fixture("30_qualdupes");
}

#[test]
fn fixture_40_english_is_byte_identical() {
    assert_fixture("40_english");
}
