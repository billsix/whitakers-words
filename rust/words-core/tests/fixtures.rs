//! End-to-end byte-parity tests against the Ada `bin/words` fixtures in `test/`.
//!
//! Each fixture's `expected.txt` is the reference output (already stripped of the
//! banner/prompt). We run the engine + formatter over the fixture input and
//! compare the way the fixture harness does — `diff -Z --strip-trailing-cr`,
//! i.e. line by line with trailing whitespace (and any `\r`) removed.
//!
//! The whole interactive transcript is produced ([`session::run`]) and trimmed
//! as the harness trims the Ada's. Only the fixtures the current engine covers
//! are asserted; `10_aeneid` needs tricks/syncope and prefixes.

use std::path::PathBuf;

use words_core::engine::Db;
use words_core::session;

fn repo_root() -> PathBuf {
    // Resolve at runtime (walk up from the cwd for INFLECTS.LAT) so the tests work
    // whether built on the host or run in the container, where the repo is mounted
    // at a different absolute path than CARGO_MANIFEST_DIR was baked with.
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
    path.pop(); // rust/
    path.pop(); // repo root
    path
}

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
    let mut lines: Vec<String> = text.lines().map(|l| l.trim_end().to_string()).collect();
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines
}

fn assert_fixture(db: &Db, name: &str) {
    let dir: PathBuf = repo_root().join("test").join(name);
    let input: String = std::fs::read_to_string(dir.join("input.txt")).unwrap();
    let expected: String = std::fs::read_to_string(dir.join("expected.txt")).unwrap();
    let got: String = run(db, &input);
    assert_eq!(
        normalize(&got),
        normalize(&expected),
        "fixture {name} did not match the Ada oracle"
    );
}

#[test]
fn fixture_05_multusque_is_byte_identical() {
    let db: Db = Db::load_from_dir(&repo_root()).unwrap();
    assert_fixture(&db, "05_multusque");
}

#[test]
fn fixture_20_ius_is_byte_identical() {
    let db: Db = Db::load_from_dir(&repo_root()).unwrap();
    assert_fixture(&db, "20_ius");
}

#[test]
fn fixture_30_qualdupes_is_byte_identical() {
    let db: Db = Db::load_from_dir(&repo_root()).unwrap();
    assert_fixture(&db, "30_qualdupes");
}

#[test]
fn fixture_40_english_is_byte_identical() {
    let db: Db = Db::load_from_dir(&repo_root()).unwrap();
    assert_fixture(&db, "40_english");
}
