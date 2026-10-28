//! End-to-end byte-parity tests against the Ada `bin/words` fixtures in `test/`.
//!
//! Each fixture's `expected.txt` is the reference output (already stripped of the
//! banner/prompt). We run the engine + formatter over the fixture input and
//! compare the way the fixture harness does — `diff -Z --strip-trailing-cr`,
//! i.e. line by line with trailing whitespace (and any `\r`) removed.
//!
//! Only the fixtures the current engine covers are asserted here; the rest need
//! features not yet ported (suffix application, English mode, tricks/syncope).

use std::path::PathBuf;

use words_core::engine::Db;
use words_core::format::format_word;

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

/// Strip surrounding non-alphabetic characters from a raw token (as the CLI does).
fn clean(token: &str) -> &str {
    token.trim_matches(|c: char| !c.is_ascii_alphabetic())
}

/// Produce the CLI output for a fixture input string.
fn run(db: &Db, input: &str) -> String {
    let mut out: String = String::new();
    for raw in input.split_whitespace() {
        let word: &str = clean(raw);
        if word.is_empty() {
            continue;
        }
        out.push_str(&format_word(db, &db.analyze(word)));
        out.push('\n');
    }
    out.push('\n');
    out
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
