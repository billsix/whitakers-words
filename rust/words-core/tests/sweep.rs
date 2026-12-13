//! Byte-parity tests for the Ada `List_Sweep` port, one word at a time.
//!
//! Each `tests/sweep/<word>.txt` is the Ada `bin/words <word>` output with the
//! CR it leaves on some meaning lines removed. The words exercise:
//!
//! - `gentis`: an archaic inflection trimmed, so the output ends in `*`;
//! - `manis`: of two equal inflections, the one `makeinfl`'s reverse order puts
//!   first survives (the uncommon one, which is then kept);
//! - `aequatis`: V and VPAR parses of one entry print as separate blocks, the
//!   dictionary form after the V block;
//! - `venis`: conjugation 3 4 shown as 4 1;
//! - `lustrat`: an uncommon entry trimmed beside a common one.

use std::path::{Path, PathBuf};

use words_core::engine::Db;
use words_core::session;

fn repo_root() -> PathBuf {
    // Resolve at runtime, as tests/fixtures.rs does: the container mounts the
    // repo at a different path than CARGO_MANIFEST_DIR was baked with.
    let mut dir: PathBuf = std::env::current_dir().expect("a current directory");
    loop {
        if dir.join("INFLECTS.LAT").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "INFLECTS.LAT not found above the current directory"
        );
    }
}

#[test]
fn sweep_words_match_the_ada() {
    let root: PathBuf = repo_root();
    let db: Db = Db::load_from_dir(&root).expect("load the data");
    let cases: &Path = &root.join("rust/words-core/tests/sweep");
    for word in ["gentis", "manis", "aequatis", "venis", "lustrat"] {
        let expected: String =
            std::fs::read_to_string(cases.join(format!("{word}.txt"))).expect("read a case");
        let actual: String = session::parse_latin_line(&db, word);
        assert_eq!(actual, expected, "output for {word}");
    }
}
