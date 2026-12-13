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

use std::path::PathBuf;

use words_core::engine::{self, Db};
use words_core::session;

#[test]
fn sweep_words_match_the_ada() {
    let root: PathBuf = engine::find_datadir();
    let db: Db = Db::load_from_dir(&root).expect("load the data");
    for word in ["gentis", "manis", "aequatis", "venis", "lustrat"] {
        assert_eq!(
            session::parse_latin_line(&db, word),
            std::fs::read_to_string(root.join(format!("rust/words-core/tests/sweep/{word}.txt")))
                .expect("read a case"),
            "output for {word}"
        );
    }
}
